use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::choices::read_choices;
use crate::database::{Database, DatabaseError, FileAccess};
use crate::deleted_notes::read_deleted_notes;
use crate::error::StoreError;
use crate::file_parts::{FilePart, check_file_parts_to_read, open_file_parts};
use crate::gathered_blocks::make_gathered_blocks_table;
use crate::ignored_words::read_ignored_words;
use crate::last_in_use::read_last_in_use;
use crate::library_file::{
    BUSY_WRITE_AHEAD_LOG_LIMIT, IDLE_WRITE_AHEAD_LOG_LIMIT, check_library_file_to_read,
    checkpoint_past, open_library_file,
};
use crate::part_work::{Arrival, PartWorkSender, run_part_work};
use crate::read::{read_at_launch, read_blocks, read_note};
use crate::read_around::read_around;
use crate::remote_change::write_remote_change;
use crate::requests::{StorageAnswer, StorageRequest};
use crate::save::write_save;
use crate::search::search;
use crate::search_index_merging::SearchIndexMerging;
use crate::settings::read_settings;
use crate::sidebars::read_sidebars;
use crate::window_place::read_window_place;

const IDLE_AFTER: Duration = Duration::from_millis(50);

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

/// A function the storage thread calls each time a reply is ready, from its own thread.
#[derive(Clone)]
pub struct ReplyWake(Arc<dyn Fn() + Send + Sync>);

impl ReplyWake {
    /// A wake that calls `wake`.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    /// Calls the function.
    pub fn wake(&self) {
        (self.0)();
    }
}

impl fmt::Debug for ReplyWake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReplyWake")
    }
}

/// What carries requests to storage and replies back, behind [`Storage`]: the channels to the storage thread, or a
/// test's own link that decides when each reply is ready.
pub trait StorageLink: fmt::Debug + Send {
    /// Sends a request, without waiting for it to be done.
    ///
    /// # Errors
    ///
    /// Returns an error when storage has ended.
    fn send(
        &self,
        request_number: RequestNumber,
        request: StorageRequest,
    ) -> Result<(), StorageEnded>;

    /// The next reply, if one is ready. Never waits.
    fn try_reply(&self) -> Option<StorageReply>;

    /// Waits for the next reply. `None` when storage has ended and every reply has been taken.
    fn wait_for_reply(&self) -> Option<StorageReply>;

    /// Calls `wake` each time a reply is ready from now on, and once at once, in case one became ready before.
    fn wake_on_reply(&self, wake: ReplyWake);
}

/// The caller's end of the link to storage.
///
/// Sending never waits. Replies come back in the order the requests were sent, and the caller waits for one only
/// by choice, with [`Storage::wait_for_reply`].
#[derive(Debug)]
pub struct Storage {
    link: Box<dyn StorageLink>,
}

/// The storage thread's end of the link: it answers each request in turn.
#[derive(Debug)]
pub struct StorageServer {
    arrivals: Receiver<Arrival>,
    part_work: PartWorkSender,
    file_parts: Vec<FilePart>,
    replies: Sender<StorageReply>,
    wake: Arc<Mutex<Option<ReplyWake>>>,
}

#[derive(Debug)]
struct ChannelLink {
    requests: Sender<Arrival>,
    replies: Receiver<StorageReply>,
    wake: Arc<Mutex<Option<ReplyWake>>>,
}

/// Makes the two ends of a link to the storage thread, which knows no file part.
#[must_use]
pub fn storage_link() -> (Storage, StorageServer) {
    storage_link_with_file_parts(Vec::new())
}

/// Makes the two ends of a link to the storage thread, which brings each of `file_parts` up to its version whenever
/// it opens a library file.
#[must_use]
pub fn storage_link_with_file_parts(file_parts: Vec<FilePart>) -> (Storage, StorageServer) {
    let (request_sender, request_receiver) = mpsc::channel();
    let part_work = PartWorkSender::new(request_sender.clone());
    let (reply_sender, reply_receiver) = mpsc::channel();
    let wake = Arc::new(Mutex::new(None));
    let storage = Storage::over(ChannelLink {
        requests: request_sender,
        replies: reply_receiver,
        wake: Arc::clone(&wake),
    });
    let server = StorageServer {
        arrivals: request_receiver,
        part_work,
        file_parts,
        replies: reply_sender,
        wake,
    };
    (storage, server)
}

impl StorageLink for ChannelLink {
    fn send(
        &self,
        request_number: RequestNumber,
        request: StorageRequest,
    ) -> Result<(), StorageEnded> {
        self.requests
            .send(Arrival::Request(request_number, request))
            .map_err(|_unsent| StorageEnded)
    }

    fn try_reply(&self) -> Option<StorageReply> {
        self.replies.try_recv().ok()
    }

    fn wait_for_reply(&self) -> Option<StorageReply> {
        self.replies.recv().ok()
    }

    fn wake_on_reply(&self, wake: ReplyWake) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(wake.clone());
        wake.wake();
    }
}

impl Storage {
    /// The caller's end of `link`.
    pub fn over(link: impl StorageLink + 'static) -> Self {
        Self {
            link: Box::new(link),
        }
    }

    /// Sends a request, without waiting for it to be done.
    ///
    /// # Errors
    ///
    /// Returns an error when storage has ended.
    pub fn send(
        &self,
        request_number: RequestNumber,
        request: StorageRequest,
    ) -> Result<(), StorageEnded> {
        self.link.send(request_number, request)
    }

    /// The next reply, if one is ready. Never waits.
    #[must_use]
    pub fn try_reply(&self) -> Option<StorageReply> {
        self.link.try_reply()
    }

    /// Waits for the next reply. `None` when storage has ended and every reply has been taken.
    #[must_use]
    pub fn wait_for_reply(&self) -> Option<StorageReply> {
        self.link.wait_for_reply()
    }

    /// Calls `wake`, from the storage thread, each time a reply is ready from now on, and once at once, in case one
    /// became ready before.
    pub fn wake_on_reply(&self, wake: ReplyWake) {
        self.link.wake_on_reply(wake);
    }
}

impl StorageServer {
    /// The end through which a file part's crate sends part work into this thread's queue.
    #[must_use]
    pub fn part_work_sender(&self) -> PartWorkSender {
        self.part_work.clone()
    }

    /// Answers requests and runs part work until [`StorageRequest::Close`] comes or every sending end is dropped.
    ///
    /// `open_database` opens the database file at a path with the access given: to read and write it, making it when
    /// it does not exist, or only to read it.
    pub fn serve<D: Database>(
        self,
        mut open_database: impl FnMut(&Path, FileAccess) -> Result<D, DatabaseError>,
    ) {
        let Self {
            arrivals,
            part_work,
            file_parts,
            replies,
            wake,
        } = self;
        drop(part_work);
        let mut library: Option<D> = None;
        let mut file_access = FileAccess::ReadAndWrite;
        let mut merging = SearchIndexMerging::default();
        let mut next_arrival = arrivals.recv().ok();
        while let Some(arrival) = next_arrival.take() {
            let request = match arrival {
                Arrival::Request(request_number, request) => Some((request_number, request)),
                Arrival::PartWork(work) => {
                    run_part_work(library.as_mut(), file_access, work);
                    None
                }
            };
            if let Some((request_number, request)) = request {
                let closing = matches!(request, StorageRequest::Close);
                file_access = access_of(&request).unwrap_or(file_access);
                merging.take_in(&request);
                let reply = StorageReply {
                    request_number,
                    answer: answer(&mut library, &mut open_database, &file_parts, request),
                };
                if replies.send(reply).is_err() {
                    return;
                }
                let wake = wake.lock().unwrap_or_else(PoisonError::into_inner).clone();
                if let Some(wake) = wake {
                    wake.wake();
                }
                if closing {
                    drop(arrivals);
                    return;
                }
            }
            let library = writable(&mut library, file_access);
            next_arrival = merge_and_checkpoint_until_arrival(library, &mut merging, &arrivals);
        }
    }
}

fn merge_and_checkpoint_until_arrival<D: Database>(
    mut library: Option<&mut D>,
    merging: &mut SearchIndexMerging,
    arrivals: &Receiver<Arrival>,
) -> Option<Arrival> {
    let mut arrived = arrivals.try_recv();
    while matches!(arrived, Err(TryRecvError::Empty))
        && merged_some_pages(library.as_deref_mut(), merging)
    {
        checkpoint_between(library.as_deref_mut(), BUSY_WRITE_AHEAD_LOG_LIMIT);
        arrived = arrivals.try_recv();
    }
    match arrived.or_else(|_nothing_waits| arrivals.recv_timeout(IDLE_AFTER)) {
        Ok(arrival) => {
            checkpoint_between(library, BUSY_WRITE_AHEAD_LOG_LIMIT);
            Some(arrival)
        }
        Err(RecvTimeoutError::Timeout) => {
            checkpoint_between(library, IDLE_WRITE_AHEAD_LOG_LIMIT);
            arrivals.recv().ok()
        }
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

const TRIED_AGAIN_AFTER_THE_NEXT_ARRIVAL: bool = false;

fn merged_some_pages<D: Database>(
    library: Option<&mut D>,
    merging: &mut SearchIndexMerging,
) -> bool {
    library.is_some_and(|database| {
        merging
            .merge_some(database)
            .unwrap_or(TRIED_AGAIN_AFTER_THE_NEXT_ARRIVAL)
    })
}

const fn access_of(request: &StorageRequest) -> Option<FileAccess> {
    match request {
        StorageRequest::Open(_) => Some(FileAccess::ReadAndWrite),
        StorageRequest::OpenToRead(_) => Some(FileAccess::ReadOnly),
        _ => None,
    }
}

fn writable<D>(library: &mut Option<D>, file_access: FileAccess) -> Option<&mut D> {
    library
        .as_mut()
        .filter(|_| file_access == FileAccess::ReadAndWrite)
}

fn checkpoint_between<D: Database>(library: Option<&mut D>, limit: u64) {
    if let Some(database) = library {
        let _tried_again_later = checkpoint_past(database, limit);
    }
}

fn answer<D: Database>(
    library: &mut Option<D>,
    open_database: &mut impl FnMut(&Path, FileAccess) -> Result<D, DatabaseError>,
    file_parts: &[FilePart],
    request: StorageRequest,
) -> Result<StorageAnswer, StoreError> {
    match request {
        StorageRequest::Open(path) => {
            *library = None;
            let database = open_database(&path, FileAccess::ReadAndWrite)?;
            *library = Some(ready_to_write(database, &path, file_parts)?);
            Ok(StorageAnswer::Opened)
        }
        StorageRequest::OpenToRead(path) => {
            *library = None;
            let mut database = open_database(&path, FileAccess::ReadOnly)?;
            check_library_file_to_read(&mut database)?;
            check_file_parts_to_read(&mut database, file_parts)?;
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
        StorageRequest::ReadSettings => Ok(StorageAnswer::Settings(read_settings(open(library)?)?)),
        StorageRequest::ReadIgnoredWords => Ok(StorageAnswer::IgnoredWords(read_ignored_words(
            open(library)?,
        )?)),
        StorageRequest::ReadSidebars => Ok(StorageAnswer::Sidebars(read_sidebars(open(library)?)?)),
        StorageRequest::ReadChoices => Ok(StorageAnswer::Choices(read_choices(open(library)?)?)),
        StorageRequest::ReadLastInUse => {
            Ok(StorageAnswer::LastInUse(read_last_in_use(open(library)?)?))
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
        StorageRequest::ReadDeletedNotes(notebook) => Ok(StorageAnswer::DeletedNotes(
            read_deleted_notes(open(library)?, notebook)?,
        )),
        StorageRequest::Search(request) => {
            Ok(StorageAnswer::SearchHits(search(open(library)?, &request)?))
        }
        StorageRequest::Save(save) => {
            write_save(open(library)?, &save)?;
            Ok(StorageAnswer::Saved)
        }
        StorageRequest::ApplyRemoteChange(change) => Ok(StorageAnswer::RemoteChangeWritten(
            Box::new(write_remote_change(open(library)?, *change)?),
        )),
    }
}

fn ready_to_write<D: Database>(
    mut database: D,
    path: &Path,
    file_parts: &[FilePart],
) -> Result<D, StoreError> {
    open_library_file(&mut database, path)?;
    open_file_parts(&mut database, file_parts)?;
    make_gathered_blocks_table(&mut database)?;
    Ok(database)
}

fn open<D>(library: &mut Option<D>) -> Result<&mut D, StoreError> {
    library.as_mut().ok_or(StoreError::NotOpen)
}

/// PROTOTYPE: storage that answers each request on the calling thread as it is sent, where a platform has no threads.
pub fn storage_on_the_calling_thread<D: Database + Send + 'static>(
    open_database: impl FnMut(&Path, FileAccess) -> Result<D, DatabaseError> + Send + 'static,
) -> Storage {
    Storage::over(CallingThreadLink(Mutex::new(CallingThreadState {
        library: None,
        open_database: Box::new(open_database),
        replies: std::collections::VecDeque::new(),
        wake: None,
    })))
}

type OpenDatabase<D> = Box<dyn FnMut(&Path, FileAccess) -> Result<D, DatabaseError> + Send>;

struct CallingThreadState<D> {
    library: Option<D>,
    open_database: OpenDatabase<D>,
    replies: std::collections::VecDeque<StorageReply>,
    wake: Option<ReplyWake>,
}

struct CallingThreadLink<D>(Mutex<CallingThreadState<D>>);

impl<D> fmt::Debug for CallingThreadLink<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CallingThreadLink")
    }
}

impl<D: Database + Send> StorageLink for CallingThreadLink<D> {
    fn send(&self, request_number: RequestNumber, request: StorageRequest) -> Result<(), StorageEnded> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let CallingThreadState { library, open_database, replies, wake } = &mut *state;
        let answer = answer(library, open_database, &[], request);
        replies.push_back(StorageReply { request_number, answer });
        if let Some(wake) = wake {
            wake.wake();
        }
        Ok(())
    }

    fn try_reply(&self) -> Option<StorageReply> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).replies.pop_front()
    }

    fn wait_for_reply(&self) -> Option<StorageReply> {
        self.try_reply()
    }

    fn wake_on_reply(&self, wake: ReplyWake) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).wake = Some(wake.clone());
        wake.wake();
    }
}
