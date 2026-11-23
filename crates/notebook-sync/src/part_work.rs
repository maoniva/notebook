use std::fmt;

use notebook_store::{
    ChangeNumber, ContentId, PartTransaction, PartWork, QueuedChange, RemoteChangeReceipt,
    StoreError, StoredContent,
};
use sync_protocol::{Cursor, Version};

use crate::sync_tables::{
    Agreed, forget_agreed, read_agreed, read_cursor, write_agreed, write_cursor, write_version,
};

/// One read or write of the engine's on the storage thread, as plain data.
///
/// [`SyncPartWork::run`] runs it against a [`PartTransaction`]. The rounds give it, and the sync thread and the
/// multi-device harness run the same ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncPartWork {
    /// Read the stored pull cursor.
    ReadCursor,
    /// Store the pull cursor, for a page that brought no remote change to carry it.
    WriteCursor(Cursor),
    /// Read each record's notebook, note or block as stored, its change number and what was agreed for it.
    ReadForMerge(Vec<ContentId>),
    /// Read up to `count` rows of the change queue after `after`, oldest first, each with what was agreed for it.
    ReadChangeQueue {
        /// The change number to read after.
        after: ChangeNumber,
        /// How many rows at most.
        count: u32,
    },
    /// Store what the server did with a push.
    RecordsPushed(Vec<PushedRecord>),
}

/// What the server did with one queued record, as the engine stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushedRecord {
    /// Saved: the payload sent is the new base at this version, and the queue row is settled.
    Saved {
        /// The record.
        id: ContentId,
        /// The change number read with it.
        change_number: ChangeNumber,
        /// What was agreed.
        agreed: Agreed,
    },
    /// Deleted on the server, or nothing to send: the queue row is settled, and what was agreed forgotten when
    /// `forget` says so.
    Settled {
        /// The record.
        id: ContentId,
        /// The change number read with it.
        change_number: ChangeNumber,
        /// Whether what was agreed is forgotten, as for a record deleted on both.
        forget: bool,
    },
    /// The server's version of the record is now this one, or none: it is sent again against it.
    VersionMoved {
        /// The record.
        id: ContentId,
        /// The version to send against next.
        version: Option<Version>,
    },
}

/// A record as the merge reads it: its content as stored, with its change number, and what was agreed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadRecord {
    /// The record.
    pub id: ContentId,
    /// Its notebook, note or block as stored.
    pub stored: StoredContent,
    /// What was agreed for it.
    pub agreed: Option<Agreed>,
}

/// A row of the change queue, with what was agreed for the record it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedRecord {
    /// The row.
    pub change: QueuedChange,
    /// What was agreed.
    pub agreed: Option<Agreed>,
}

/// What a piece of the engine's part work gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartWorkAnswer {
    /// The stored cursor.
    Cursor(Option<Cursor>),
    /// The records read for a merge.
    ForMerge(Vec<ReadRecord>),
    /// The rows of the change queue read.
    ChangeQueue(Vec<QueuedRecord>),
    /// The write is done.
    Done,
}

impl SyncPartWork {
    /// Runs the work in `transaction`.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn run(&self, transaction: &mut PartTransaction<'_>) -> Result<PartWorkAnswer, StoreError> {
        match self {
            Self::ReadCursor => Ok(PartWorkAnswer::Cursor(read_cursor(transaction)?)),
            Self::WriteCursor(cursor) => {
                write_cursor(transaction, *cursor)?;
                Ok(PartWorkAnswer::Done)
            }
            Self::ReadForMerge(ids) => {
                let mut read = Vec::with_capacity(ids.len());
                for &id in ids {
                    read.push(ReadRecord {
                        id,
                        stored: transaction.read_content(id)?,
                        agreed: read_agreed(transaction, id)?,
                    });
                }
                Ok(PartWorkAnswer::ForMerge(read))
            }
            Self::ReadChangeQueue { after, count } => {
                let changes = transaction.read_change_queue(*after, *count)?;
                let mut queued = Vec::with_capacity(changes.len());
                for change in changes {
                    let agreed = read_agreed(transaction, change.id)?;
                    queued.push(QueuedRecord { change, agreed });
                }
                Ok(PartWorkAnswer::ChangeQueue(queued))
            }
            Self::RecordsPushed(pushed) => {
                for record in pushed {
                    store_pushed(transaction, record)?;
                }
                Ok(PartWorkAnswer::Done)
            }
        }
    }
}

fn store_pushed(
    transaction: &mut PartTransaction<'_>,
    record: &PushedRecord,
) -> Result<(), StoreError> {
    match record {
        PushedRecord::Saved {
            id,
            change_number,
            agreed,
        } => {
            write_agreed(transaction, *id, agreed)?;
            transaction.settle_change(*id, *change_number)?;
        }
        PushedRecord::Settled {
            id,
            change_number,
            forget,
        } => {
            if *forget {
                forget_agreed(transaction, *id)?;
            }
            transaction.settle_change(*id, *change_number)?;
        }
        PushedRecord::VersionMoved { id, version } => write_version(transaction, *id, *version)?,
    }
    Ok(())
}

/// Part work that runs a [`SyncPartWork`] and hands its answer to a function once the transaction is over.
pub struct SyncPartWorkJob {
    work: SyncPartWork,
    answer: Option<Result<PartWorkAnswer, StoreError>>,
    hand_over: Box<dyn FnOnce(Result<PartWorkAnswer, StoreError>) + Send>,
}

impl SyncPartWorkJob {
    /// The job of running `work`, whose answer goes to `hand_over`, from the storage thread.
    pub fn new(
        work: SyncPartWork,
        hand_over: impl FnOnce(Result<PartWorkAnswer, StoreError>) + Send + 'static,
    ) -> Self {
        Self {
            work,
            answer: None,
            hand_over: Box::new(hand_over),
        }
    }
}

impl fmt::Debug for SyncPartWorkJob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncPartWorkJob")
            .field("work", &self.work)
            .finish_non_exhaustive()
    }
}

impl PartWork for SyncPartWorkJob {
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError> {
        let answer = self.work.run(transaction)?;
        self.answer = Some(Ok(answer));
        Ok(())
    }

    fn finish(self: Box<Self>, outcome: Result<(), StoreError>) {
        let answer = match outcome {
            Ok(()) => self.answer.unwrap_or(Ok(PartWorkAnswer::Done)),
            Err(error) => Err(error),
        };
        (self.hand_over)(answer);
    }
}

/// What a remote change's receipt stores for one of its items once it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiptRecord {
    /// The server's copy is what was agreed.
    Agreed(Agreed),
    /// The record is gone from the server: nothing is agreed.
    Gone,
}

/// The engine's receipt of a remote change: for each item written, what was agreed, and the pull cursor when every
/// item was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncReceipt {
    /// One for each item of the remote change, in its order.
    pub records: Vec<(ContentId, ReceiptRecord)>,
    /// The cursor the page this change ends brings, stored only when no item was refused.
    pub cursor: Option<Cursor>,
}

impl RemoteChangeReceipt for SyncReceipt {
    fn run(
        &mut self,
        transaction: &mut PartTransaction<'_>,
        written: &[ContentId],
    ) -> Result<(), StoreError> {
        for (id, record) in &self.records {
            if !written.contains(id) {
                continue;
            }
            match record {
                ReceiptRecord::Agreed(agreed) => write_agreed(transaction, *id, agreed)?,
                ReceiptRecord::Gone => forget_agreed(transaction, *id)?,
            }
        }
        if let Some(cursor) = self.cursor.filter(|_| written.len() == self.records.len()) {
            write_cursor(transaction, cursor)?;
        }
        Ok(())
    }
}
