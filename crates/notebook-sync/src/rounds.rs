use std::collections::VecDeque;
use std::fmt;

use notebook_model::{NoteId, NotebookId};
use notebook_store::{ContentId, StoreError};
use notebook_sync_contract::{RemoteChangeNumber, SyncStatus, ToApp, ToEngine};
use sync_protocol::{
    Cursor, Generation, LibraryId, PullReply, PullRequest, PushRequest, Sequence, ServerAnswer,
    ServerFailure, ServerRecord, SignedIn, Timestamp,
};

use crate::access::SyncAccess;
use crate::account::{AccountReply, AccountRequest};
use crate::joining::Joining;
use crate::part_work::{PartWorkAnswer, PushedRecord, SyncPartWork};
use crate::pulling::{PulledRecord, opened_records};
use crate::pushing::PushBatch;
use crate::record_names::content_of_record_name;
use crate::sources::EngineSources;

mod applying;
mod connecting;
mod pulling_from_start;
mod push_passes;
mod starter_drop;

use pulling_from_start::PageToConfirm;
use starter_drop::PageAfterDrop;

/// The most records a remote change holds, so that writing one keeps a save waiting no longer than a short write.
pub const SLICE_RECORDS: usize = 16;

/// The most rows of the change queue one piece of part work reads.
pub const QUEUE_ROWS_READ: u32 = 64;

/// The most results of a push one piece of part work stores.
pub const PUSHED_RECORDS_WRITTEN: usize = 64;

/// The most notes one piece of part work reads to learn whether each holds a block.
pub const NOTES_READ_FOR_BLOCKS: usize = 64;

/// The most pushes a round makes before it yields to another (`docs/design/sync.md`, "Pushing").
pub const PUSH_PASSES: u32 = 8;

/// How long a round moves records before the engine tells `Syncing`, so that a short round, such as the push after a
/// save, leaves the status line as it was (`docs/design/sync.md`, "The sync status").
pub const SYNCING_TOLD_AFTER_MILLISECONDS: u64 = 1_000;

/// How many times the records of a slice storage refused are read and merged again within a round.
pub const SLICE_ATTEMPTS: u32 = 3;

const FIRST_CURSOR: Cursor = Cursor {
    generation: Generation::SMALLEST,
    seq: Sequence::SMALLEST,
    floor: Sequence::SMALLEST,
};

/// How a round ended, which whoever steps the rounds backs off on (`docs/design/sync.md`, "Rounds").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoundEnding {
    /// Without a failure, which starts the backoff's doublings again.
    WithoutFailure,
    /// On the server's failure: no reply, a refusal the rounds do not handle, or a reply that breaks the protocol.
    ServerFailed(ServerFailure),
    /// On a failure on this device: storage, the key store, or an answer that does not fit what the rounds asked.
    DeviceFailed,
}

/// What the rounds want done next, which whoever steps them does and answers.
#[derive(Debug)]
pub enum RoundStep {
    /// Ask the server for a page, signed in as given; answer with [`SyncRounds::take_pull_answer`].
    Pull(SignedIn, PullRequest),
    /// Push to the server, signed in as given; answer with [`SyncRounds::take_push_answer`].
    Push(SignedIn, PushRequest),
    /// Ask the server a request of joining; answer with [`SyncRounds::take_account_answer`].
    Account(AccountRequest),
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
/// A round first connects, at the first and after a return to the front or a failure: it reads the key store and
/// the file, and signs in to the oldest library, joining it or starting one as "Joining" in `docs/design/sync.md`
/// says. Then it pulls every page from the stored cursor, applies each in slices of at most [`SLICE_RECORDS`]
/// records as remote changes, one at a time, reading and merging again those storage refused; after joining it drops
/// an untouched starter notebook; then it pushes what the change queue holds, in passes, until it holds nothing to
/// send or [`PUSH_PASSES`] are made; and last, once the queue is empty, it deletes a younger library it left.
pub struct SyncRounds {
    access: Option<SyncAccess>,
    sources: Box<dyn EngineSources>,
    joining: Joining,
    connect_wanted: bool,
    reconnects: u32,
    starter: Option<NotebookId>,
    left_library: Option<LibraryId>,
    lifecycle: EngineLifecycle,
    round_wanted: bool,
    status: Option<SyncStatus>,
    steps: VecDeque<RoundStep>,
    state: RoundState,
    next_change: u64,
    generation: Generation,
    progress: RoundProgress,
    ending: Option<RoundEnding>,
}

#[derive(Debug, Default)]
struct RoundProgress {
    started_at: Timestamp,
    records_moved: bool,
    cursor_held_back: bool,
    pulled_from_start: bool,
    refusals_pulled_from_start: u32,
    left_out_of_pushes: Vec<ContentId>,
    sent_unchanged: Vec<ContentId>,
    notes_touched: Vec<NoteId>,
    server_failure: Option<ServerFailure>,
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
    Connecting,
    Leaving,
    DroppingStarter {
        change: Option<RemoteChangeNumber>,
        page: PageAfterDrop,
    },
    ReadingCursor,
    StartingPullFromStart,
    Pulling,
    ConfirmingPage(PageToConfirm),
    ReadingUnconfirmed(Cursor),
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
        tombstoned: Vec<ContentId>,
        unwritten: Vec<PushedRecord>,
    },
    QueueingBeside {
        pass: u32,
        conflicts: Vec<ServerRecord>,
        tombstoned: Vec<ContentId>,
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
    DeleteUnconfirmed {
        after: Option<ContentId>,
        cursor: Cursor,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Awaited {
    ReadForMerge,
    ChangeApplied(RemoteChangeNumber),
    NotesWithoutBlocks,
    BlocksGiven(RemoteChangeNumber),
    CursorWritten,
}

impl SyncRounds {
    /// Rounds for a device whose time and random bytes come from `sources`. They start nothing before the first
    /// [`ToEngine::Foreground`].
    pub fn new(sources: impl EngineSources + 'static) -> Self {
        Self {
            access: None,
            sources: Box::new(sources),
            joining: Joining::default(),
            connect_wanted: true,
            reconnects: 0,
            starter: None,
            left_library: None,
            lifecycle: EngineLifecycle::NotStarted,
            round_wanted: false,
            status: None,
            steps: VecDeque::new(),
            state: RoundState::Resting,
            next_change: 1,
            generation: Generation::SMALLEST,
            progress: RoundProgress::default(),
            ending: None,
        }
    }

    /// Takes a message of the sync contract from the app.
    pub fn take_message(&mut self, message: ToEngine) {
        match message {
            ToEngine::Foreground => {
                if self.lifecycle == EngineLifecycle::NotStarted {
                    self.lifecycle = EngineLifecycle::Started;
                }
                self.read_key_store_again();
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
            ToEngine::KeyStoreAnswered(answer) => self.take_key_store_answer(answer),
            ToEngine::Background => {}
        }
    }

    /// The library and the session the rounds sync with, once the device is signed in to one.
    #[must_use]
    pub fn signed_in(&self) -> Option<SignedIn> {
        self.access.as_ref().map(|access| access.signed)
    }

    /// Asks for a round that first reads the key store again, as at a return to the front and every 10 minutes in
    /// front, since the key store says nothing when a library's key arrives.
    pub const fn read_key_store_again(&mut self) {
        self.connect_wanted = true;
        self.round_wanted = true;
    }

    /// How the round that ended last ended, once, so that whoever steps the rounds backs off on it.
    pub const fn take_round_ending(&mut self) -> Option<RoundEnding> {
        self.ending.take()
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
        if !matches!(self.state, RoundState::Resting) {
            self.tell_syncing_when_due();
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
        self.reconnects = 0;
        self.progress = RoundProgress {
            started_at: self.sources.now(),
            ..RoundProgress::default()
        };
        if self.access.is_none() || self.connect_wanted {
            self.connect_wanted = false;
            self.connect();
            return;
        }
        self.read_cursor();
    }

    fn read_cursor(&mut self) {
        self.state = RoundState::ReadingCursor;
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadCursor));
    }

    fn end_round(&mut self, status: SyncStatus) {
        self.state = RoundState::Resting;
        let server_failure = self.progress.server_failure.take();
        self.ending = Some(match status {
            SyncStatus::Offline | SyncStatus::Unavailable => {
                server_failure.map_or(RoundEnding::DeviceFailed, RoundEnding::ServerFailed)
            }
            SyncStatus::UpToDate
            | SyncStatus::Syncing
            | SyncStatus::SomeUnreadable
            | SyncStatus::NewerFormat => RoundEnding::WithoutFailure,
        });
        self.tell_status(status);
    }

    const fn cursor_waits(&self) -> bool {
        self.progress.cursor_held_back || self.progress.pulled_from_start
    }

    fn tell_syncing_when_due(&mut self) {
        let syncing_for = self
            .sources
            .now()
            .get()
            .saturating_sub(self.progress.started_at.get());
        if self.progress.records_moved
            && syncing_for >= SYNCING_TOLD_AFTER_MILLISECONDS
            && self.status != Some(SyncStatus::Syncing)
        {
            self.status = Some(SyncStatus::Syncing);
            self.steps
                .push_front(RoundStep::Tell(ToApp::Status(SyncStatus::Syncing)));
        }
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
                self.progress.records_moved |=
                    !reply.records.is_empty() || !reply.deletions.is_empty();
                self.generation = reply.cursor.generation;
                let then = match (reply.more_coming, self.progress.pulled_from_start) {
                    (true, _) => AfterApplying::PullNext(reply.cursor),
                    (false, true) => AfterApplying::DeleteUnconfirmed {
                        after: None,
                        cursor: reply.cursor,
                    },
                    (false, false) => AfterApplying::Push(1),
                };
                let records =
                    opened_records(self.syncing_access(), &reply.records, &reply.deletions);
                if self.progress.pulled_from_start {
                    let held = reply
                        .records
                        .iter()
                        .filter_map(|record| content_of_record_name(record.name.as_str()))
                        .collect();
                    self.confirm_page(PageToConfirm::new(held, records, reply.cursor, then));
                } else {
                    self.apply_page(records, reply.cursor, then);
                }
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
            (joining @ (RoundState::Connecting | RoundState::Leaving), answer) => {
                self.state = joining;
                let outcome = self.joining.take_part_work_answer(answer);
                self.follow_joining(outcome);
            }
            (
                RoundState::DroppingStarter { change: None, page },
                PartWorkAnswer::StarterToDrop(removed),
            ) => self.drop_starter(removed, page),
            (RoundState::ReadingCursor, PartWorkAnswer::Cursor(cursor)) => {
                let cursor = cursor.unwrap_or(FIRST_CURSOR);
                self.generation = cursor.generation;
                self.pull(cursor);
            }
            (RoundState::StartingPullFromStart, PartWorkAnswer::Done) => {
                self.pull(self.start_cursor());
            }
            (RoundState::ConfirmingPage(page), PartWorkAnswer::Done) => self.confirm_page(page),
            (RoundState::ReadingUnconfirmed(cursor), answer) => {
                self.take_unconfirmed(cursor, answer);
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
                    tombstoned,
                    unwritten,
                },
                PartWorkAnswer::Done,
            ) => {
                if unwritten.is_empty() {
                    self.records_pushed_stored(pass, conflicts, sent, tombstoned);
                } else {
                    self.write_pushed(pass, conflicts, sent, tombstoned, unwritten);
                }
            }
            (
                RoundState::QueueingBeside {
                    pass,
                    conflicts,
                    tombstoned,
                },
                PartWorkAnswer::QueuedBeside { queued, last },
            ) => self.queued_beside(pass, conflicts, tombstoned, queued, last),
            (_, _) => self.end_round(SyncStatus::Unavailable),
        }
    }

    fn pull(&mut self, cursor: Cursor) {
        self.progress.pulled_from_start |= cursor.seq == Sequence::SMALLEST;
        self.state = RoundState::Pulling;
        let signed = self.syncing_access().signed;
        self.steps
            .push_back(RoundStep::Pull(signed, PullRequest { cursor }));
    }
}
