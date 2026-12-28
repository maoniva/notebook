use std::fmt;
use std::sync::mpsc::Sender;

use notebook_model::{Block, BlockId, NoteId, NotebookId, OrderKey};

use crate::change_queue::{
    self, ChangeNumber, ContentId, QueuedChange, StoredContent, SyncedNotebook, read_content,
};
use crate::database::{Database, FileAccess};
use crate::error::StoreError;
use crate::library_file::{in_read_transaction, in_write_transaction};
use crate::requests::StorageRequest;
use crate::storage::{RequestNumber, StorageEnded};

/// Work that a file part's crate sends the storage thread, which runs it in one write transaction, between its other
/// requests and in the order it arrived. Storage does not know what it does.
///
/// It carries its own way to answer: [`PartWork::finish`] is called once the transaction has committed or rolled
/// back, so an answer sent from there never tells of a write that did not happen.
pub trait PartWork: Send {
    /// Does the work inside the transaction. An error rolls the whole transaction back.
    ///
    /// # Errors
    ///
    /// Returns why the work failed, which [`PartWork::finish`] is then given.
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError>;

    /// Called once, after the transaction: `Ok` when it committed, or why the work did not run or was rolled back.
    fn finish(self: Box<Self>, outcome: Result<(), StoreError>);
}

/// What part work is given inside its transaction, for the part's own tables and for storage's.
///
/// It gives the [`Database`] interface for the part's own statements on its own tables, and storage's own reads of
/// notebooks, notes, blocks, synced settings, ignored words and the change queue. It gives no write of a notebook, note
/// or block of storage's own. The [`Database`] it hands out could run any statement, and the check `database-queries`
/// keeps a part's statements to its own module, whose tables start with its name.
pub struct PartTransaction<'a> {
    database: &'a mut dyn Database,
}

impl fmt::Debug for PartTransaction<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PartTransaction")
    }
}

impl<'a> PartTransaction<'a> {
    pub(crate) fn new(database: &'a mut dyn Database) -> Self {
        Self { database }
    }

    /// The database, for the part's own statements on its own tables.
    pub fn database(&mut self) -> &mut dyn Database {
        self.database
    }

    /// What `content` names as stored, with its change number when the change queue holds it.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_content(&mut self, content: ContentId) -> Result<StoredContent, StoreError> {
        read_content(&mut self.database, content)
    }

    /// Every block of `note`, in order.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_note_blocks(&mut self, note: NoteId) -> Result<Vec<Block>, StoreError> {
        change_queue::read_note_blocks(&mut self.database, note)
    }

    /// The block of `note` that holds `order_key`, if one does.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_block_at_order_key(
        &mut self,
        note: NoteId,
        order_key: &OrderKey,
    ) -> Result<Option<Block>, StoreError> {
        change_queue::read_block_at_order_key(&mut self.database, note, order_key)
    }

    /// The order key of the block of `note` that comes right after `order_key`, if one does.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_order_key_after(
        &mut self,
        note: NoteId,
        order_key: &OrderKey,
    ) -> Result<Option<OrderKey>, StoreError> {
        change_queue::read_order_key_after(&mut self.database, note, order_key)
    }

    /// Whether `notebook` holds any note, in Recently Deleted or not.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    pub fn read_notebook_holds_notes(&mut self, notebook: NotebookId) -> Result<bool, StoreError> {
        change_queue::notebook_holds_notes(&mut self.database, notebook)
    }

    /// Up to `count` of the blocks of `note`, by id.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_block_ids_of_note(
        &mut self,
        note: NoteId,
        count: u32,
    ) -> Result<Vec<BlockId>, StoreError> {
        change_queue::block_ids_of_note(&mut self.database, note, count)
    }

    /// Every notebook, by id, each with its synced settings.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_notebooks(&mut self) -> Result<Vec<SyncedNotebook>, StoreError> {
        change_queue::read_notebooks(&mut self.database)
    }

    /// Every note of `notebook`, in Recently Deleted or not, by id.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_notebook_notes(&mut self, notebook: NotebookId) -> Result<Vec<NoteId>, StoreError> {
        change_queue::read_notebook_notes(&mut self.database, notebook)
    }

    /// Up to `count` rows of the change queue whose number is after `after`, oldest first, each with what it names
    /// as stored now.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or a row that cannot be read.
    pub fn read_change_queue(
        &mut self,
        after: ChangeNumber,
        count: u32,
    ) -> Result<Vec<QueuedChange>, StoreError> {
        change_queue::read_change_queue(&mut self.database, after, count)
    }

    /// Settles the change queue's row for `content` by the queue rule, removing it only if its number is still
    /// `change_number`, and says whether it was removed.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    pub fn settle_change(
        &mut self,
        content: ContentId,
        change_number: ChangeNumber,
    ) -> Result<bool, StoreError> {
        change_queue::settle_change(&mut self.database, content, change_number)
    }

    /// Puts `content` in the change queue with a new change number, unless the queue holds it already, so that the
    /// sync engine sends it in a later push.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    pub fn queue_change(&mut self, content: ContentId) -> Result<(), StoreError> {
        change_queue::queue_change(&mut self.database, content)
    }

    /// Queues every notebook, then every note, then every block, then the library's settings when it holds a synced
    /// value, then its ignored words when it holds one, each with a new change number.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    pub fn queue_everything(&mut self) -> Result<(), StoreError> {
        change_queue::queue_everything(&mut self.database)
    }
}

/// What arrives at the storage thread, in the order it was sent: a request of the interface thread's, or part work.
pub enum Arrival {
    /// A request, with the number its reply carries back.
    Request(RequestNumber, StorageRequest),
    /// Part work, which answers by itself.
    PartWork(Box<dyn PartWork>),
}

impl fmt::Debug for Arrival {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(number, request) => f
                .debug_tuple("Request")
                .field(number)
                .field(request)
                .finish(),
            Self::PartWork(_) => f.write_str("PartWork"),
        }
    }
}

/// The end a file part's crate sends part work through, into the same queue as the interface thread's requests.
#[derive(Clone, Debug)]
pub struct PartWorkSender {
    arrivals: Sender<Arrival>,
}

impl PartWorkSender {
    pub(crate) const fn new(arrivals: Sender<Arrival>) -> Self {
        Self { arrivals }
    }

    /// Sends `work`, without waiting for it to be done.
    ///
    /// # Errors
    ///
    /// Returns an error when storage has ended; the work is then dropped without being finished.
    pub fn send(&self, work: Box<dyn PartWork>) -> Result<(), StorageEnded> {
        self.arrivals
            .send(Arrival::PartWork(work))
            .map_err(|_unsent| StorageEnded)
    }
}

/// Runs `work` in one transaction on the open library, a write transaction unless the library was opened only to
/// read, or finishes it with [`StoreError::NotOpen`] when none is open.
pub fn run_part_work<D: Database>(
    library: Option<&mut D>,
    file_access: FileAccess,
    mut work: Box<dyn PartWork>,
) {
    let outcome = library.map_or(Err(StoreError::NotOpen), |database| {
        let run = |database: &mut D| {
            let mut transaction = PartTransaction { database };
            work.run(&mut transaction)
        };
        match file_access {
            FileAccess::ReadAndWrite => in_write_transaction(database, run),
            FileAccess::ReadOnly => in_read_transaction(database, run),
        }
    });
    work.finish(outcome);
}
