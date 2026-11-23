use std::collections::VecDeque;
use std::fmt;

use notebook_store::{ChangeNumber, ContentId, RemoteChange, StoreError};
use notebook_sync_contract::{RemoteChangeNumber, SyncStatus, ToApp, ToEngine};
use sync_protocol::{
    Cursor, Generation, PullReply, PullRequest, PushReply, PushRequest, Sequence, ServerAnswer,
    ServerFailure, ServerRecord,
};

use crate::access::SyncAccess;
use crate::merging::{merged_slice, record_to_read};
use crate::part_work::{MergeReading, PartWorkAnswer, QueuedRecord, SyncPartWork, SyncReceipt};
use crate::pulling::{PulledRecord, opened_records};
use crate::pushing::PushBatch;

/// The most records a remote change holds, so that writing one keeps a save waiting no longer than a short write.
pub const SLICE_RECORDS: usize = 32;

/// The most rows of the change queue one piece of part work reads.
pub const QUEUE_ROWS_READ: u32 = 64;

/// The most pushes a round makes, so that two devices that keep conflicting cannot loop for ever.
pub const PUSH_PASSES: u32 = 8;

/// How many times the records of a slice storage refused are read and merged again within a round.
pub const SLICE_ATTEMPTS: u32 = 3;

const FIRST_CURSOR: Cursor = Cursor {
    generation: Generation::SMALLEST,
    seq: Sequence::SMALLEST,
    floor: Sequence::SMALLEST,
};

/// What the rounds want done next, which whoever steps them does and answers.
#[derive(Debug)]
pub enum RoundStep {
    /// Ask the server for a page; answer with [`SyncRounds::take_pull_answer`].
    Pull(PullRequest),
    /// Push to the server; answer with [`SyncRounds::take_push_answer`].
    Push(PushRequest),
    /// Run part work on the storage thread; answer with [`SyncRounds::take_part_work_answer`].
    RunPartWork(SyncPartWork),
    /// Send the app a message of the sync contract.
    Tell(ToApp),
    /// Wait: something sent is not answered yet.
    Wait,
    /// Nothing to do until a message comes.
    Rest,
}

/// The engine's rounds as a state machine, which does no input or output of its own.
///
/// Its inputs are the sync contract's messages, the server's answers and the answers to part work, and its outputs
/// the [`RoundStep`]s.
///
/// A round pulls every page from the stored cursor, applies each in slices of at most [`SLICE_RECORDS`] records as
/// remote changes, one at a time, reading and merging again those storage refused, and then pushes what the change
/// queue holds, in passes, until it holds nothing to send.
pub struct SyncRounds {
    access: SyncAccess,
    nonces: Box<dyn FnMut() -> [u8; 12] + Send>,
    lifecycle: EngineLifecycle,
    round_wanted: bool,
    status: Option<SyncStatus>,
    steps: VecDeque<RoundStep>,
    state: RoundState,
    next_change: u64,
    generation: Generation,
    cursor_held_back: bool,
}

impl fmt::Debug for SyncRounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncRounds")
            .field("state", &self.state)
            .field("round_wanted", &self.round_wanted)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EngineLifecycle {
    NotStarted,
    Started,
    Closed,
}

#[derive(Debug)]
enum RoundState {
    Resting,
    ReadingCursor,
    Pulling,
    Applying(Applying),
    ReadingQueue {
        pass: u32,
        batch: PushBatch,
    },
    Pushing {
        pass: u32,
        batch: PushBatch,
    },
    WritingPushed {
        pass: u32,
        conflicts: Vec<ServerRecord>,
        sent: bool,
    },
}

#[derive(Debug)]
struct Applying {
    deleted_in_page: Vec<ContentId>,
    waiting: Vec<PulledRecord>,
    slice: Vec<PulledRecord>,
    attempts: u32,
    cursor: Option<Cursor>,
    cursor_stored: bool,
    then: AfterApplying,
    awaited: Awaited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterApplying {
    PullNext(Cursor),
    Push(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Awaited {
    ReadForMerge,
    ChangeApplied(RemoteChangeNumber),
    CursorWritten,
}

impl SyncRounds {
    /// Rounds for a device with `access`, sealing with the nonces `nonces` gives. They start nothing before the first
    /// [`ToEngine::Foreground`].
    pub fn new(access: SyncAccess, nonces: impl FnMut() -> [u8; 12] + Send + 'static) -> Self {
        Self {
            access,
            nonces: Box::new(nonces),
            lifecycle: EngineLifecycle::NotStarted,
            round_wanted: false,
            status: None,
            steps: VecDeque::new(),
            state: RoundState::Resting,
            next_change: 1,
            generation: Generation::SMALLEST,
            cursor_held_back: false,
        }
    }

    /// Takes a message of the sync contract from the app.
    pub fn take_message(&mut self, message: ToEngine) {
        match message {
            ToEngine::Foreground => {
                if self.lifecycle == EngineLifecycle::NotStarted {
                    self.lifecycle = EngineLifecycle::Started;
                }
                self.round_wanted = true;
            }
            ToEngine::Saved => self.round_wanted = true,
            ToEngine::Close => {
                self.lifecycle = EngineLifecycle::Closed;
                self.steps.clear();
                self.state = RoundState::Resting;
            }
            ToEngine::ChangeApplied { change, refused } => {
                self.take_change_applied(change, &refused);
            }
            ToEngine::Background | ToEngine::KeyStoreAnswered(_) => {}
        }
    }

    /// The access the rounds sync with.
    #[must_use]
    pub const fn access(&self) -> &SyncAccess {
        &self.access
    }

    /// Asks for a round, as the server saying another device changed something does.
    pub const fn want_round(&mut self) {
        self.round_wanted = true;
    }

    /// The next thing to do.
    pub fn next_step(&mut self) -> RoundStep {
        if self.lifecycle == EngineLifecycle::Closed {
            return RoundStep::Rest;
        }
        if let Some(step) = self.steps.pop_front() {
            return step;
        }
        if matches!(self.state, RoundState::Resting) {
            if !(self.lifecycle == EngineLifecycle::Started && self.round_wanted) {
                return RoundStep::Rest;
            }
            self.start_round();
            return self.steps.pop_front().unwrap_or(RoundStep::Wait);
        }
        RoundStep::Wait
    }

    fn start_round(&mut self) {
        self.round_wanted = false;
        self.cursor_held_back = false;
        self.tell_status(SyncStatus::Syncing);
        self.state = RoundState::ReadingCursor;
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadCursor));
    }

    fn end_round(&mut self, status: SyncStatus) {
        self.state = RoundState::Resting;
        self.tell_status(status);
    }

    fn fail_round(&mut self, failure: &ServerFailure) {
        let status = match failure {
            ServerFailure::NoReply => SyncStatus::Offline,
            ServerFailure::Refused(_) | ServerFailure::BrokeProtocol(_) => SyncStatus::Unavailable,
        };
        self.end_round(status);
    }

    fn tell_status(&mut self, status: SyncStatus) {
        if self.status != Some(status) {
            self.status = Some(status);
            self.steps.push_back(RoundStep::Tell(ToApp::Status(status)));
        }
    }

    /// Takes the answer to the last [`RoundStep::Pull`].
    pub fn take_pull_answer(&mut self, answer: ServerAnswer<PullReply>) {
        if !matches!(self.state, RoundState::Pulling) {
            return;
        }
        match answer {
            Ok(reply) => {
                self.generation = reply.cursor.generation;
                let then = if reply.more_coming {
                    AfterApplying::PullNext(reply.cursor)
                } else {
                    AfterApplying::Push(1)
                };
                let records = opened_records(&self.access, &reply.records, &reply.deletions);
                self.start_applying(records, Some(reply.cursor), then);
            }
            Err(failure) => self.fail_round(&failure),
        }
    }

    /// Takes the answer to the last [`RoundStep::Push`].
    pub fn take_push_answer(&mut self, answer: ServerAnswer<PushReply>) {
        let RoundState::Pushing { pass, batch } =
            std::mem::replace(&mut self.state, RoundState::Resting)
        else {
            return;
        };
        match answer {
            Ok(reply) => {
                let (pushed, conflicts) = batch.results(reply);
                self.state = RoundState::WritingPushed {
                    pass,
                    conflicts,
                    sent: true,
                };
                self.steps
                    .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(pushed)));
            }
            Err(failure) => self.fail_round(&failure),
        }
    }

    /// Takes the answer to the last [`RoundStep::RunPartWork`].
    pub fn take_part_work_answer(&mut self, answer: Result<PartWorkAnswer, StoreError>) {
        let Ok(answer) = answer else {
            self.end_round(SyncStatus::Unavailable);
            return;
        };
        match (
            std::mem::replace(&mut self.state, RoundState::Resting),
            answer,
        ) {
            (RoundState::ReadingCursor, PartWorkAnswer::Cursor(cursor)) => {
                let cursor = cursor.unwrap_or(FIRST_CURSOR);
                self.generation = cursor.generation;
                self.pull(cursor);
            }
            (RoundState::Applying(applying), answer) => self.take_applying_answer(applying, answer),
            (RoundState::ReadingQueue { pass, batch }, PartWorkAnswer::ChangeQueue(rows)) => {
                self.take_queue_rows(pass, batch, rows);
            }
            (
                RoundState::WritingPushed {
                    pass,
                    conflicts,
                    sent,
                },
                PartWorkAnswer::Done,
            ) => {
                if !conflicts.is_empty() {
                    let records = opened_records(&self.access, &conflicts, &[]);
                    self.start_applying(records, None, AfterApplying::Push(pass + 1));
                } else if sent {
                    self.start_push_pass(pass + 1);
                } else {
                    self.end_round(SyncStatus::UpToDate);
                }
            }
            (_, _) => self.end_round(SyncStatus::Unavailable),
        }
    }

    fn pull(&mut self, cursor: Cursor) {
        self.state = RoundState::Pulling;
        self.steps
            .push_back(RoundStep::Pull(PullRequest { cursor }));
    }

    fn start_applying(
        &mut self,
        records: Vec<PulledRecord>,
        cursor: Option<Cursor>,
        then: AfterApplying,
    ) {
        let applying = Applying {
            deleted_in_page: records
                .iter()
                .filter(|pulled| pulled.copy.is_none())
                .map(|pulled| pulled.id)
                .collect(),
            waiting: records,
            slice: Vec::new(),
            attempts: 0,
            cursor,
            cursor_stored: false,
            then,
            awaited: Awaited::ReadForMerge,
        };
        self.next_slice(applying);
    }

    fn next_slice(&mut self, mut applying: Applying) {
        if applying.waiting.is_empty() {
            self.finish_page(applying);
            return;
        }
        let rest = applying.waiting.split_off(slice_length(&applying.waiting));
        applying.slice = std::mem::replace(&mut applying.waiting, rest);
        applying.attempts = 0;
        self.read_slice(applying);
    }

    fn read_slice(&mut self, mut applying: Applying) {
        let records = applying.slice.iter().map(record_to_read).collect();
        applying.awaited = Awaited::ReadForMerge;
        self.state = RoundState::Applying(applying);
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadForMerge(records)));
    }

    fn take_applying_answer(&mut self, mut applying: Applying, answer: PartWorkAnswer) {
        match (applying.awaited, answer) {
            (Awaited::ReadForMerge, PartWorkAnswer::ForMerge(reading)) => {
                self.send_remote_change(applying, &reading);
            }
            (Awaited::CursorWritten, PartWorkAnswer::Done) => {
                applying.cursor_stored = true;
                self.after_page(applying.then);
            }
            _ => self.end_round(SyncStatus::Unavailable),
        }
    }

    fn send_remote_change(&mut self, mut applying: Applying, reading: &MergeReading) {
        let mut items = Vec::new();
        let mut records = Vec::new();
        for (item, receipt) in merged_slice(
            &applying.slice,
            reading,
            &applying.deleted_in_page,
            &mut *self.nonces,
        ) {
            records.push((item.id, receipt));
            items.push(item);
        }
        if items.is_empty() {
            self.next_slice(applying);
            return;
        }
        let ends_page = applying.waiting.is_empty();
        let cursor = applying
            .cursor
            .filter(|_| ends_page && !self.cursor_held_back);
        let change = RemoteChangeNumber(self.next_change);
        self.next_change += 1;
        applying.awaited = Awaited::ChangeApplied(change);
        applying.cursor_stored = cursor.is_some();
        self.state = RoundState::Applying(applying);
        self.steps.push_back(RoundStep::Tell(ToApp::RemoteChange {
            change,
            remote_change: RemoteChange {
                items,
                receipt: Box::new(SyncReceipt { records, cursor }),
            },
        }));
    }

    fn take_change_applied(&mut self, change: RemoteChangeNumber, refused: &[ContentId]) {
        let RoundState::Applying(applying) = &self.state else {
            return;
        };
        if applying.awaited != Awaited::ChangeApplied(change) {
            return;
        }
        let RoundState::Applying(mut applying) =
            std::mem::replace(&mut self.state, RoundState::Resting)
        else {
            return;
        };
        if refused.is_empty() {
            self.next_slice(applying);
            return;
        }
        applying.cursor_stored = false;
        applying.attempts += 1;
        applying.slice.retain(|pulled| refused.contains(&pulled.id));
        if applying.attempts >= SLICE_ATTEMPTS {
            self.cursor_held_back = true;
            self.next_slice(applying);
            return;
        }
        self.read_slice(applying);
    }

    fn finish_page(&mut self, mut applying: Applying) {
        match applying.cursor {
            Some(cursor) if !applying.cursor_stored && !self.cursor_held_back => {
                applying.awaited = Awaited::CursorWritten;
                self.state = RoundState::Applying(applying);
                self.steps
                    .push_back(RoundStep::RunPartWork(SyncPartWork::WriteCursor(cursor)));
            }
            _ => self.after_page(applying.then),
        }
    }

    fn after_page(&mut self, then: AfterApplying) {
        match then {
            AfterApplying::PullNext(cursor) => self.pull(cursor),
            AfterApplying::Push(pass) => self.start_push_pass(pass),
        }
    }

    fn start_push_pass(&mut self, pass: u32) {
        if pass > PUSH_PASSES {
            self.end_round(SyncStatus::UpToDate);
            return;
        }
        self.read_queue(pass, PushBatch::default(), ChangeNumber(0));
    }

    fn read_queue(&mut self, pass: u32, batch: PushBatch, after: ChangeNumber) {
        self.state = RoundState::ReadingQueue { pass, batch };
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadChangeQueue {
                after,
                count: QUEUE_ROWS_READ,
            }));
    }

    fn take_queue_rows(&mut self, pass: u32, mut batch: PushBatch, rows: Vec<QueuedRecord>) {
        let read_every_row = rows.len() < usize::try_from(QUEUE_ROWS_READ).unwrap_or(usize::MAX);
        let after = rows.last().map(|row| row.change.change_number);
        for row in rows {
            let nonce = (self.nonces)();
            batch.add(&self.access, row, nonce);
        }
        if let Some(after) = after.filter(|_| !read_every_row && !batch.is_full()) {
            self.read_queue(pass, batch, after);
            return;
        }
        if batch.sends_nothing() {
            let settled = batch.take_settled();
            self.state = RoundState::WritingPushed {
                pass,
                conflicts: Vec::new(),
                sent: false,
            };
            self.steps
                .push_back(RoundStep::RunPartWork(SyncPartWork::RecordsPushed(settled)));
            return;
        }
        let request = batch.request(self.generation);
        self.state = RoundState::Pushing { pass, batch };
        self.steps.push_back(RoundStep::Push(request));
    }
}

/// How many of `waiting` the next slice takes: at most [`SLICE_RECORDS`], and a notebook's deletion starts a slice of
/// its own, so that it is read once the notes the page deletes are gone.
fn slice_length(waiting: &[PulledRecord]) -> usize {
    let most = waiting.len().min(SLICE_RECORDS);
    let starts_with_notebook_deletion = |pulled: &PulledRecord| {
        pulled.copy.is_none() && matches!(pulled.id, ContentId::Notebook(_))
    };
    match waiting.first() {
        Some(first) if starts_with_notebook_deletion(first) => most,
        _ => waiting[..most]
            .iter()
            .position(starts_with_notebook_deletion)
            .unwrap_or(most),
    }
}
