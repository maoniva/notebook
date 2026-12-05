use std::fmt;

use notebook_model::{Block, NoteId, NotebookId, OrderKey};
use notebook_store::{
    ChangeNumber, Content, ContentId, NotebookToPut, PartTransaction, PartWork, QueuedChange,
    RemoteChangeReceipt, StoreError, StoredContent,
};
use sync_protocol::{Cursor, Generation, Version};

mod reading_beside;

use reading_beside::read_beside;

use crate::payloads::content_from_payload;
use crate::starter::{starter_notebook_to_drop, untouched_starter_notebook};
use crate::sync_tables::{
    Agreed, JoinedLibrary, StoredSession, SyncLibraryRow, confirm_records, forget_agreed,
    forget_left_library, parent_of, point_at_library, read_agreed, read_agreed_children,
    read_cursor, read_sync_library, read_unconfirmed, start_pull_from_start, write_agreed,
    write_cursor, write_session, write_version,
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
    /// Read each record's notebook, note or block as stored, its change number and what was agreed for it; for a
    /// block, who holds its place in the server's copy and in this device's; and every notebook when a record is one.
    ReadForMerge(Vec<RecordToRead>),
    /// Read up to `count` rows of the change queue after `after`, oldest first, each with what was agreed for it.
    ReadChangeQueue {
        /// The change number to read after.
        after: ChangeNumber,
        /// How many rows at most.
        count: u32,
    },
    /// Store what the server did with a push.
    RecordsPushed(Vec<PushedRecord>),
    /// Read the row of `sync_library`.
    ReadSyncLibrary,
    /// Point the file at a library the device joins: forget every version, keep every base, and queue every
    /// notebook, note and block; first finding the device's untouched starter notebook, if it has one.
    JoinLibrary(JoinedLibrary),
    /// Keep the session the device signed in with.
    WriteSession(StoredSession),
    /// Forget the younger library the device left, now that it is deleted and its key gone.
    ForgetLeftLibrary,
    /// Read what dropping the untouched starter notebook removes, now that the library pulled is in the file.
    ReadStarterToDrop(NotebookId),
    /// Start a pull from the start of `generation`: the cursor at 0 and every record agreed unconfirmed, with every
    /// version forgotten and every base kept when `forget_versions` says so.
    StartPullFromStart {
        /// The library's generation.
        generation: Generation,
        /// Whether every version is forgotten, as when the library moved to another generation.
        forget_versions: bool,
    },
    /// Mark the records of a page pulled from the start as held by the server.
    ConfirmRecords(Vec<ContentId>),
    /// Read which of these notes the file holds with no block.
    ReadNotesWithoutBlocks(Vec<NoteId>),
    /// Queue what `record`, answered `tombstone`, needs that the file holds: its note and the note's notebook, when
    /// `after` is `None`, and up to [`BESIDE_TOMBSTONE_RECORDS`] of the note's other agreed blocks after `after`.
    QueueBesideTombstone {
        /// The record answered `tombstone`.
        record: ContentId,
        /// The block to queue after, or `None` for the first piece.
        after: Option<ContentId>,
    },
    /// Read up to `count` records still unconfirmed after `after`, blocks first, then notes, then notebooks.
    ReadUnconfirmed {
        /// The record to read after, or `None` for the first.
        after: Option<ContentId>,
        /// How many at most.
        count: u32,
    },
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

/// A record a merge reads, with its place in the server's copy when it is a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordToRead {
    /// The record.
    pub id: ContentId,
    /// The note and order key of the server's copy, for a block.
    pub server_place: Option<(NoteId, OrderKey)>,
    /// The record the server's copy belongs to: a note's notebook, or a block's note.
    pub server_parent: Option<ContentId>,
    /// Whether the server deleted it.
    pub deleted_on_server: bool,
}

/// What a merge reads of a slice: each record, the places its blocks take, and the notebooks.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MergeReading {
    /// Each record, in the order asked for.
    pub records: Vec<ReadRecord>,
    /// Each place of a block in the server's copy or in this device's: who holds it, and the next order key.
    pub places: Vec<PlaceRead>,
    /// Every notebook, each with its change number, when a record read is a notebook; otherwise none.
    pub notebooks: Vec<(NotebookToPut, Option<ChangeNumber>)>,
    /// The records a deletion meets or brings back beside the slice's own: the note of a block the server deleted
    /// or changed, the blocks of a note it deleted, and for a note deleted on this device that the server's copy
    /// brings back, its notebook and the blocks agreed for it.
    pub related: Vec<ReadRecord>,
    /// The notebooks the server deleted that hold a note on this device.
    pub notebooks_holding_notes: Vec<NotebookId>,
}

/// A place in a note as stored: the block that holds it and the order key after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceRead {
    /// The note.
    pub note: NoteId,
    /// The order key.
    pub order_key: OrderKey,
    /// The block at that order key, with its change number, if one is there.
    pub holder: Option<(Block, Option<ChangeNumber>)>,
    /// The order key of the next block of the note, if one comes after.
    pub next: Option<OrderKey>,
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
    /// Whether its deletion waits for the deletion of what it belongs to to be answered: a block's for its note's,
    /// and a notebook's for its notes', so that the server never holds a block whose note it deleted.
    pub held_back: bool,
}

/// What a piece of the engine's part work gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartWorkAnswer {
    /// The stored cursor.
    Cursor(Option<Cursor>),
    /// What was read for a merge.
    ForMerge(MergeReading),
    /// The rows of the change queue read.
    ChangeQueue(Vec<QueuedRecord>),
    /// The write is done.
    Done,
    /// The row of `sync_library`.
    SyncLibrary(SyncLibraryRow),
    /// The file is pointed at the library joined; the device's untouched starter notebook, if it had one.
    Joined {
        /// The starter notebook.
        starter: Option<NotebookId>,
    },
    /// What dropping the starter notebook removes, blocks first, each with its change number; nothing to keep it.
    StarterToDrop(Vec<(ContentId, Option<ChangeNumber>)>),
    /// The records still unconfirmed, in order.
    Unconfirmed(Vec<ContentId>),
    /// The notes the file holds with no block.
    NotesWithoutBlocks(Vec<NoteId>),
    /// The records queued beside a record answered `tombstone`, and the last block read when more may follow.
    QueuedBeside {
        /// The records queued.
        queued: Vec<ContentId>,
        /// The block the next piece starts after, or `None` when every one is queued.
        last: Option<ContentId>,
    },
}

/// The most of a note's agreed blocks one piece of part work queues beside a record answered `tombstone`.
pub const BESIDE_TOMBSTONE_RECORDS: u32 = 64;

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
            Self::ReadForMerge(records) => Ok(PartWorkAnswer::ForMerge(read_for_merge(
                transaction,
                records,
            )?)),
            Self::ReadChangeQueue { after, count } => Ok(PartWorkAnswer::ChangeQueue(
                read_queued_records(transaction, *after, *count)?,
            )),
            Self::RecordsPushed(pushed) => {
                for record in pushed {
                    store_pushed(transaction, record)?;
                }
                Ok(PartWorkAnswer::Done)
            }
            Self::ReadSyncLibrary => {
                Ok(PartWorkAnswer::SyncLibrary(read_sync_library(transaction)?))
            }
            Self::JoinLibrary(joined) => {
                let starter = untouched_starter_notebook(transaction)?;
                point_at_library(transaction, joined)?;
                transaction.queue_everything()?;
                Ok(PartWorkAnswer::Joined { starter })
            }
            Self::WriteSession(session) => {
                write_session(transaction, *session)?;
                Ok(PartWorkAnswer::Done)
            }
            Self::ForgetLeftLibrary => {
                forget_left_library(transaction)?;
                Ok(PartWorkAnswer::Done)
            }
            Self::ReadStarterToDrop(starter) => Ok(PartWorkAnswer::StarterToDrop(
                starter_notebook_to_drop(transaction, *starter)?,
            )),
            Self::StartPullFromStart {
                generation,
                forget_versions,
            } => {
                start_pull_from_start(transaction, *generation, *forget_versions)?;
                Ok(PartWorkAnswer::Done)
            }
            Self::ConfirmRecords(records) => {
                confirm_records(transaction, records)?;
                Ok(PartWorkAnswer::Done)
            }
            Self::QueueBesideTombstone { record, after } => {
                queue_beside_tombstone(transaction, *record, *after)
            }
            Self::ReadNotesWithoutBlocks(notes) => Ok(PartWorkAnswer::NotesWithoutBlocks(
                read_notes_without_blocks(transaction, notes)?,
            )),
            Self::ReadUnconfirmed { after, count } => Ok(PartWorkAnswer::Unconfirmed(
                read_unconfirmed(transaction, *after, *count)?,
            )),
        }
    }
}

fn queue_beside_tombstone(
    transaction: &mut PartTransaction<'_>,
    record: ContentId,
    after: Option<ContentId>,
) -> Result<PartWorkAnswer, StoreError> {
    let note = match transaction.read_content(record)?.content {
        Some(Content::Note(note)) => Some(note.id),
        Some(Content::Block(note_block)) => Some(note_block.note),
        Some(Content::Notebook(_)) | None => None,
    };
    let mut queued = Vec::new();
    let Some(note) = note else {
        return Ok(PartWorkAnswer::QueuedBeside { queued, last: None });
    };
    let mut beside = Vec::new();
    if after.is_none() {
        if let Some(Content::Note(stored)) =
            transaction.read_content(ContentId::Note(note))?.content
        {
            beside.push(ContentId::Notebook(stored.notebook));
        }
        beside.push(ContentId::Note(note));
    }
    let blocks = read_agreed_children(
        transaction,
        ContentId::Note(note),
        after,
        BESIDE_TOMBSTONE_RECORDS,
    )?;
    let last = blocks
        .last()
        .map(|(block, _)| *block)
        .filter(|_| blocks.len() == BESIDE_TOMBSTONE_RECORDS as usize);
    beside.extend(blocks.into_iter().map(|(block, _)| block));
    for id in beside {
        if id != record && transaction.read_content(id)?.content.is_some() {
            transaction.queue_change(id)?;
            queued.push(id);
        }
    }
    Ok(PartWorkAnswer::QueuedBeside { queued, last })
}

fn read_notes_without_blocks(
    transaction: &mut PartTransaction<'_>,
    notes: &[NoteId],
) -> Result<Vec<NoteId>, StoreError> {
    let mut without_blocks = Vec::new();
    for note in notes {
        let stored = transaction.read_content(ContentId::Note(*note))?;
        if stored.content.is_some() && !transaction.read_note_holds_a_block(*note)? {
            without_blocks.push(*note);
        }
    }
    Ok(without_blocks)
}

fn read_queued_records(
    transaction: &mut PartTransaction<'_>,
    after: ChangeNumber,
    count: u32,
) -> Result<Vec<QueuedRecord>, StoreError> {
    let changes = transaction.read_change_queue(after, count)?;
    let mut queued = Vec::with_capacity(changes.len());
    for change in changes {
        let agreed = read_agreed(transaction, change.id)?;
        let held_back = match (&change.content, &agreed) {
            (None, Some(agreed)) => deletion_held_back(transaction, change.id, agreed)?,
            _ => false,
        };
        queued.push(QueuedRecord {
            change,
            agreed,
            held_back,
        });
    }
    Ok(queued)
}

fn deletion_held_back(
    transaction: &mut PartTransaction<'_>,
    id: ContentId,
    agreed: &Agreed,
) -> Result<bool, StoreError> {
    if let ContentId::Notebook(_) = id {
        return Ok(!read_agreed_children(transaction, id, None, 1)?.is_empty());
    }
    let Some(parent) = content_from_payload(id, &agreed.base)
        .ok()
        .and_then(|content| parent_of(&content))
        .filter(|parent| matches!(parent, ContentId::Note(_)))
    else {
        return Ok(false);
    };
    Ok(transaction.read_content(parent)?.content.is_none()
        && read_agreed(transaction, parent)?.is_some())
}

fn read_for_merge(
    transaction: &mut PartTransaction<'_>,
    to_read: &[RecordToRead],
) -> Result<MergeReading, StoreError> {
    let mut reading = MergeReading::default();
    for record in to_read {
        let stored = transaction.read_content(record.id)?;
        read_beside(transaction, &mut reading, record, &stored)?;
        let stored_place = match &stored.content {
            Some(Content::Block(note_block)) => {
                Some((note_block.note, note_block.block.order_key().clone()))
            }
            _ => None,
        };
        for (note, order_key) in record.server_place.iter().cloned().chain(stored_place) {
            if !reading
                .places
                .iter()
                .any(|place| place.note == note && place.order_key == order_key)
            {
                reading
                    .places
                    .push(read_place(transaction, note, order_key)?);
            }
        }
        reading.records.push(ReadRecord {
            id: record.id,
            stored,
            agreed: read_agreed(transaction, record.id)?,
        });
    }
    if to_read
        .iter()
        .any(|record| matches!(record.id, ContentId::Notebook(_)))
    {
        for notebook in transaction.read_notebooks()? {
            let change_number = transaction
                .read_content(ContentId::Notebook(notebook.id))?
                .change_number;
            reading.notebooks.push((notebook, change_number));
        }
    }
    Ok(reading)
}

fn read_place(
    transaction: &mut PartTransaction<'_>,
    note: NoteId,
    order_key: OrderKey,
) -> Result<PlaceRead, StoreError> {
    let holder = match transaction.read_block_at_order_key(note, &order_key)? {
        Some(block) => {
            let change_number = transaction
                .read_content(ContentId::Block(block.id()))?
                .change_number;
            Some((block, change_number))
        }
        None => None,
    };
    Ok(PlaceRead {
        next: transaction.read_order_key_after(note, &order_key)?,
        note,
        order_key,
        holder,
    })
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
    /// Nothing changes in what was agreed, as for a record the merge changed beside the slice's own.
    Unchanged,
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
                ReceiptRecord::Unchanged => {}
            }
        }
        if let Some(cursor) = self.cursor.filter(|_| written.len() == self.records.len()) {
            write_cursor(transaction, cursor)?;
        }
        Ok(())
    }
}
