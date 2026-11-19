use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};

use crate::database::{Database, DatabaseError};
use crate::error::StoreError;
use crate::library_file::open_library_file;
use crate::read::{read_at_launch, read_blocks, read_note};
use crate::read_around::read_around;
use crate::requests::{StorageAnswer, StorageRequest};
use crate::save::write_save;
use crate::text_size::read_text_size;
use crate::window_place::read_window_place;

/// The number the caller gives a request, which its reply carries back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestNumber(pub u64);

/// The storage thread's answer to one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageReply {
    /// The number the request was sent with.
    pub request_number: RequestNumber,
    /// What storage did, or why it could not.
    pub answer: Result<StorageAnswer, StoreError>,
}

/// The storage thread has ended, so it takes no more requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageEnded;

impl fmt::Display for StorageEnded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the storage thread has ended")
    }
}

impl Error for StorageEnded {}

/// The caller's end of the link to the storage thread.
///
/// Sending never waits. Replies come back in the order the requests were sent, and the caller waits for one only
/// by choice, with [`Storage::wait_for_reply`].
#[derive(Debug)]
pub struct Storage {
    requests: Sender<(RequestNumber, StorageRequest)>,
    replies: Receiver<StorageReply>,
}

/// The storage thread's end of the link: it answers each request in turn.
#[derive(Debug)]
pub struct StorageServer {
    requests: Receiver<(RequestNumber, StorageRequest)>,
    replies: Sender<StorageReply>,
}

/// Makes the two ends of a link to the storage thread.
#[must_use]
pub fn storage_link() -> (Storage, StorageServer) {
    let (request_sender, request_receiver) = mpsc::channel();
    let (reply_sender, reply_receiver) = mpsc::channel();
    let storage = Storage {
        requests: request_sender,
        replies: reply_receiver,
    };
    let server = StorageServer {
        requests: request_receiver,
        replies: reply_sender,
    };
    (storage, server)
}

impl Storage {
    /// Sends a request, without waiting for it to be done.
    ///
    /// # Errors
    ///
    /// Returns an error when the storage thread has ended.
    pub fn send(
        &self,
        request_number: RequestNumber,
        request: StorageRequest,
    ) -> Result<(), StorageEnded> {
        self.requests
            .send((request_number, request))
            .map_err(|_unsent| StorageEnded)
    }

    /// The next reply, if one has come. Never waits.
    #[must_use]
    pub fn try_reply(&self) -> Option<StorageReply> {
        self.replies.try_recv().ok()
    }

    /// Waits for the next reply. `None` when the storage thread has ended and every reply has been taken.
    #[must_use]
    pub fn wait_for_reply(&self) -> Option<StorageReply> {
        self.replies.recv().ok()
    }
}

impl StorageServer {
    /// Answers requests until [`StorageRequest::Close`] comes or the caller's end is dropped.
    ///
    /// `open_database` opens the database file at a path, making it when it does not exist.
    pub fn serve<D: Database>(
        self,
        mut open_database: impl FnMut(&Path) -> Result<D, DatabaseError>,
    ) {
        let mut library: Option<D> = None;
        self.serve_with(|request| answer(&mut library, &mut open_database, request));
    }

    /// Answers each request with what `answer` gives, in the order they came, until [`StorageRequest::Close`] comes
    /// or the caller's end is dropped.
    ///
    /// A test answers requests its own way through this, such as by passing them on to another storage thread.
    pub fn serve_with(
        self,
        mut answer: impl FnMut(StorageRequest) -> Result<StorageAnswer, StoreError>,
    ) {
        for (request_number, request) in self.requests {
            let closing = request == StorageRequest::Close;
            let reply = StorageReply {
                request_number,
                answer: answer(request),
            };
            if self.replies.send(reply).is_err() || closing {
                return;
            }
        }
    }
}

fn answer<D: Database>(
    library: &mut Option<D>,
    open_database: &mut impl FnMut(&Path) -> Result<D, DatabaseError>,
    request: StorageRequest,
) -> Result<StorageAnswer, StoreError> {
    match request {
        StorageRequest::Open(path) => {
            *library = None;
            let mut database = open_database(&path)?;
            open_library_file(&mut database)?;
            *library = Some(database);
            Ok(StorageAnswer::Opened)
        }
        StorageRequest::ReadWindowPlace => Ok(StorageAnswer::WindowPlace(read_window_place(
            open(library)?,
        )?)),
        StorageRequest::Close => {
            *library = None;
            Ok(StorageAnswer::Closed)
        }
        StorageRequest::ReadTextSize => {
            Ok(StorageAnswer::TextSize(read_text_size(open(library)?)?))
        }
        StorageRequest::ReadAtLaunch(launch) => {
            let notebook = read_at_launch(open(library)?, &launch)?;
            Ok(StorageAnswer::ReadAtLaunch(notebook.map(Box::new)))
        }
        StorageRequest::ReadBlocks(blocks) => {
            Ok(StorageAnswer::Blocks(read_blocks(open(library)?, &blocks)?))
        }
        StorageRequest::ReadNote(note) => {
            Ok(StorageAnswer::Blocks(read_note(open(library)?, &note)?))
        }
        StorageRequest::ReadAround(place) => Ok(StorageAnswer::BlocksAround(read_around(
            open(library)?,
            &place,
        )?)),
        StorageRequest::Save(save) => {
            write_save(open(library)?, &save)?;
            Ok(StorageAnswer::Saved)
        }
    }
}

fn open<D>(library: &mut Option<D>) -> Result<&mut D, StoreError> {
    library.as_mut().ok_or(StoreError::NotOpen)
}
