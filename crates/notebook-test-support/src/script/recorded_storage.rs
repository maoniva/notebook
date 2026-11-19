use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use notebook_store::{
    DatabaseError, Direction, RequestNumber, Storage, StorageAnswer, StorageRequest, StoreError,
    storage_link,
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
    block_reads: Vec<BlockRead>,
    refusing_saves: bool,
    save_time: Duration,
}

/// The storage a script's app talks to: every request goes on to the real storage thread, and the answers to saves
/// are recorded. The script can make storage refuse saves, or take longer over each.
#[derive(Clone, Debug, Default)]
pub struct RecordedStorage(Arc<Mutex<Recording>>);

impl RecordedStorage {
    /// Starts a thread that passes every request on to `real` and its reply back, and returns the end the app
    /// talks to.
    pub fn link(&self, real: Storage) -> Result<Storage, String> {
        let (storage, server) = storage_link();
        let recording = self.clone();
        thread::Builder::new()
            .name("recorded storage".to_owned())
            .spawn(move || {
                let mut next_number = 0;
                server.serve_with(|request| {
                    next_number += 1;
                    recording.answer(&real, RequestNumber(next_number), request)
                });
            })
            .map_err(|error| format!("the recorded storage thread cannot start: {error}"))?;
        Ok(storage)
    }

    /// Makes storage refuse every save from now on, or write them again.
    pub fn refuse_saves(&self, refusing: bool) {
        self.with(|recording| recording.refusing_saves = refusing);
    }

    /// Makes storage take `time` more over each save from now on, on the wall clock.
    pub fn take_time_over_saves(&self, time: Duration) {
        self.with(|recording| recording.save_time = time);
    }

    /// The answers to saves since the last call, in order.
    pub fn take_save_answers(&self) -> Vec<SaveAnswer> {
        self.with(|recording| std::mem::take(&mut recording.save_answers))
    }

    /// The reads of blocks sent since the last call, in order.
    pub fn take_block_reads(&self) -> Vec<BlockRead> {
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
        let (refusing, save_time) =
            self.with(|recording| (recording.refusing_saves, recording.save_time));
        if is_save {
            thread::sleep(save_time);
        }
        let answer = if is_save && refusing {
            Err(StoreError::Database(DatabaseError::new(
                "the script makes storage refuse saves",
            )))
        } else {
            real.send(number, request)
                .map_err(|_ended| StoreError::NotOpen)?;
            real.wait_for_reply()
                .map_or(Err(StoreError::NotOpen), |reply| reply.answer)
        };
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

const fn block_read(request: &StorageRequest) -> Option<BlockRead> {
    match request {
        StorageRequest::ReadAtLaunch(_) => Some(BlockRead::AtLaunch),
        StorageRequest::ReadBlocks(read) => Some(match read.direction {
            Direction::Forward => BlockRead::Forward,
            Direction::Backward => BlockRead::Backward,
        }),
        StorageRequest::ReadNote(_) => Some(BlockRead::Note),
        StorageRequest::ReadAround(_) => Some(BlockRead::AroundPlace),
        _ => None,
    }
}
