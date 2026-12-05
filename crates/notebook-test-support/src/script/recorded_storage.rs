use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use notebook_store::{
    DatabaseError, Direction, ReplyWake, RequestNumber, Storage, StorageAnswer, StorageEnded,
    StorageLink, StorageReply, StorageRequest, StoreError,
};

/// What storage answered to one save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveAnswer {
    Saved,
    Refused,
}

/// The words for each answer to a save.
pub const SAVE_ANSWERS: &[(&str, SaveAnswer)] = &[
    ("saved", SaveAnswer::Saved),
    ("refused", SaveAnswer::Refused),
];

/// A write the app sent storage that storage answered: a save written, or a remote change and how many of its items
/// were written and refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryWrite {
    Save,
    RemoteChange { written: usize, refused: usize },
}

/// Which read of blocks the app sent storage, and how many blocks it asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SentBlockRead {
    pub read: BlockRead,
    pub count: Option<u32>,
}

/// Which read of blocks the app sent storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRead {
    AtLaunch,
    Forward,
    Backward,
    Note,
    AroundPlace,
}

/// The words for each read of blocks.
pub const BLOCK_READS: &[(&str, BlockRead)] = &[
    ("at launch", BlockRead::AtLaunch),
    ("forward", BlockRead::Forward),
    ("backward", BlockRead::Backward),
    ("of a note", BlockRead::Note),
    ("around a place", BlockRead::AroundPlace),
];

#[derive(Debug, Default)]
struct Recording {
    save_answers: Vec<SaveAnswer>,
    library_writes: Vec<LibraryWrite>,
    block_reads: Vec<SentBlockRead>,
    refusing_saves: bool,
    refusing_block_reads: bool,
    save_time: Duration,
    holding_replies: bool,
    ready: VecDeque<StorageReply>,
    held: VecDeque<HeldReply>,
    wake: Option<ReplyWake>,
}

#[derive(Debug)]
struct HeldReply {
    reply: StorageReply,
    text_searched_for: Option<String>,
}

/// The storage a script's app talks to: every request goes on to the real storage thread, whose reply the link
/// waits for, so that each reply is ready by the time the app next looks, unless the script holds replies back.
/// The answers to saves and the reads of blocks are recorded. The script can make storage refuse saves, or take
/// longer over each.
#[derive(Clone, Debug, Default)]
pub struct RecordedStorage(Arc<Mutex<Recording>>);

#[derive(Debug)]
struct RecordedLink {
    real: Storage,
    recording: RecordedStorage,
}

/// Starts a storage thread for a test of the app outside a script.
///
/// Every reply is ready by the time the app next looks, as a script's storage is, so that what a frame shows does
/// not depend on how fast the storage thread ran.
///
/// # Errors
///
/// The error of the system when the storage thread cannot be started.
pub fn start_storage_that_answers_at_once() -> std::io::Result<Storage> {
    Ok(RecordedStorage::default().link(notebook_store_sqlite::start_storage_thread()?))
}

impl RecordedStorage {
    /// The end the app talks to, passing every request on to `real`.
    pub fn link(&self, real: Storage) -> Storage {
        self.with(|recording| {
            recording.ready.clear();
            recording.held.clear();
            recording.wake = None;
        });
        Storage::over(RecordedLink {
            real,
            recording: self.clone(),
        })
    }

    /// Makes storage refuse every save from now on, or write them again.
    pub fn refuse_saves(&self, refusing: bool) {
        self.with(|recording| recording.refusing_saves = refusing);
    }

    /// Makes storage refuse every read of blocks from now on, without reading.
    pub fn refuse_block_reads(&self) {
        self.with(|recording| recording.refusing_block_reads = true);
    }

    /// Makes storage take `time` more over each save from now on, on the wall clock.
    pub fn take_time_over_saves(&self, time: Duration) {
        self.with(|recording| recording.save_time = time);
    }

    /// Makes storage keep each reply from now on until [`Self::let_replies_through`], unless the app waits for it.
    pub fn hold_replies_back(&self, holding: bool) {
        self.with(|recording| recording.holding_replies = holding);
    }

    /// Makes every reply held back ready, in order, and wakes the app if there was any.
    pub fn let_replies_through(&self) {
        let wake = self.with(|recording| {
            let any = !recording.held.is_empty();
            let held = std::mem::take(&mut recording.held);
            recording
                .ready
                .extend(held.into_iter().map(|held| held.reply));
            recording.wake.clone().filter(|_| any)
        });
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    /// Makes the replies held back ready, in order, up to the reply to the first search for `text` held back, and
    /// wakes the app.
    ///
    /// # Errors
    ///
    /// No reply to a search for `text` is held back: the message names the searches that are.
    pub fn let_replies_through_to_search(&self, text: &str) -> Result<(), String> {
        let wake = self.with(|recording| {
            let Some(last) = recording
                .held
                .iter()
                .position(|held| held.text_searched_for.as_deref() == Some(text))
            else {
                let searches: Vec<String> = recording
                    .held
                    .iter()
                    .filter_map(|held| held.text_searched_for.as_ref())
                    .map(|searched| format!("{searched:?}"))
                    .collect();
                return Err(format!(
                    "no reply to a search for {text:?} is held back; the searches held back are for {}",
                    if searches.is_empty() {
                        "nothing".to_owned()
                    } else {
                        searches.join(", ")
                    }
                ));
            };
            let through = recording.held.drain(..=last).map(|held| held.reply);
            recording.ready.extend(through);
            Ok(recording.wake.clone())
        })?;
        if let Some(wake) = wake {
            wake.wake();
        }
        Ok(())
    }

    /// The answers to saves since the last call, in order.
    pub fn take_save_answers(&self) -> Vec<SaveAnswer> {
        self.with(|recording| std::mem::take(&mut recording.save_answers))
    }

    /// The writes storage answered since the last call, in order.
    pub fn take_library_writes(&self) -> Vec<LibraryWrite> {
        self.with(|recording| std::mem::take(&mut recording.library_writes))
    }

    /// The reads of blocks sent since the last call, in order.
    pub fn take_block_reads(&self) -> Vec<SentBlockRead> {
        self.with(|recording| std::mem::take(&mut recording.block_reads))
    }

    fn with<T>(&self, change: impl FnOnce(&mut Recording) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn answer(
        &self,
        real: &Storage,
        number: RequestNumber,
        request: StorageRequest,
    ) -> Result<StorageAnswer, StoreError> {
        let is_save = matches!(request, StorageRequest::Save(_));
        if let Some(read) = block_read(&request) {
            self.with(|recording| recording.block_reads.push(read));
        }
        let (refusing, refusing_reads, save_time) = self.with(|recording| {
            (
                recording.refusing_saves,
                recording.refusing_block_reads,
                recording.save_time,
            )
        });
        if is_save {
            thread::sleep(save_time);
        }
        let answer = if is_save && refusing {
            Err(StoreError::Database(DatabaseError::new(
                "the script makes storage refuse saves",
            )))
        } else if refusing_reads && block_read(&request).is_some() {
            Err(StoreError::Database(DatabaseError::new(
                "the script makes storage refuse reads of blocks",
            )))
        } else {
            real.send(number, request)
                .map_err(|_ended| StoreError::NotOpen)?;
            real.wait_for_reply()
                .map_or(Err(StoreError::NotOpen), |reply| reply.answer)
        };
        let write = match &answer {
            Ok(StorageAnswer::Saved) => Some(LibraryWrite::Save),
            Ok(StorageAnswer::RemoteChangeWritten(written)) => Some(LibraryWrite::RemoteChange {
                written: written.written.len(),
                refused: written.refused.len(),
            }),
            _ => None,
        };
        if let Some(write) = write {
            self.with(|recording| recording.library_writes.push(write));
        }
        if is_save {
            let save_answer = if answer.is_ok() {
                SaveAnswer::Saved
            } else {
                SaveAnswer::Refused
            };
            self.with(|recording| recording.save_answers.push(save_answer));
        }
        answer
    }
}

impl StorageLink for RecordedLink {
    fn send(
        &self,
        request_number: RequestNumber,
        request: StorageRequest,
    ) -> Result<(), StorageEnded> {
        let text_searched_for = match &request {
            StorageRequest::Search(search) => Some(search.text.clone()),
            _ => None,
        };
        let answer = self.recording.answer(&self.real, request_number, request);
        let reply = StorageReply {
            request_number,
            answer,
        };
        let wake = self.recording.with(|recording| {
            if recording.holding_replies {
                recording.held.push_back(HeldReply {
                    reply,
                    text_searched_for,
                });
                None
            } else {
                recording.ready.push_back(reply);
                recording.wake.clone()
            }
        });
        if let Some(wake) = wake {
            wake.wake();
        }
        Ok(())
    }

    fn try_reply(&self) -> Option<StorageReply> {
        self.recording.with(|recording| recording.ready.pop_front())
    }

    fn wait_for_reply(&self) -> Option<StorageReply> {
        self.recording.with(|recording| {
            recording
                .ready
                .pop_front()
                .or_else(|| recording.held.pop_front().map(|held| held.reply))
        })
    }

    fn wake_on_reply(&self, wake: ReplyWake) {
        self.recording
            .with(|recording| recording.wake = Some(wake.clone()));
        wake.wake();
    }
}

const fn block_read(request: &StorageRequest) -> Option<SentBlockRead> {
    let (read, count) = match request {
        StorageRequest::ReadAtLaunch(_) => (BlockRead::AtLaunch, None),
        StorageRequest::ReadBlocks(read) => (
            match read.direction {
                Direction::Forward => BlockRead::Forward,
                Direction::Backward => BlockRead::Backward,
            },
            Some(read.count),
        ),
        StorageRequest::ReadNote(_) => (BlockRead::Note, None),
        StorageRequest::ReadAround(_) => (BlockRead::AroundPlace, None),
        _ => return None,
    };
    Some(SentBlockRead { read, count })
}
