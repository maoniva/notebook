use notebook_sync_contract::{KeyStoreAnswer, SyncStatus, ToApp};
use sync_protocol::{ErrorReply, ServerAnswer, ServerFailure};

use super::{AccountReply, RoundState, RoundStep, SyncRounds};
use crate::access::SyncAccess;
use crate::joining::{JoinOutcome, JoinStep, Joining};
use crate::part_work::SyncPartWork;

const RECONNECTS_IN_A_ROUND: u32 = 2;

impl SyncRounds {
    pub(super) fn connect(&mut self) {
        self.state = RoundState::Connecting;
        let outcome = self.joining.connect();
        self.follow_joining(outcome);
    }

    pub(super) fn reconnect(&mut self, start: impl FnOnce(&mut Joining) -> JoinOutcome) {
        if self.reconnects >= RECONNECTS_IN_A_ROUND {
            self.end_round(SyncStatus::Unavailable);
            return;
        }
        self.reconnects += 1;
        self.progress.server_failure = None;
        self.access = None;
        self.state = RoundState::Connecting;
        let outcome = start(&mut self.joining);
        self.follow_joining(outcome);
    }

    pub(super) fn fail_round(&mut self, failure: &ServerFailure) {
        self.progress.server_failure = Some(failure.clone());
        match failure {
            ServerFailure::Refused(ErrorReply::NotFound) => {
                if let Some(library) = self.signed_in().map(|signed| signed.library) {
                    self.reconnect(|joining| joining.library_gone(library));
                    return;
                }
            }
            ServerFailure::Refused(ErrorReply::Unauthorized) => {
                self.reconnect(Joining::sign_in_again);
                return;
            }
            ServerFailure::Refused(ErrorReply::CursorExpired) => {
                self.pull_from_start(self.generation, false);
                return;
            }
            ServerFailure::Refused(ErrorReply::GenerationMismatch { generation }) => {
                self.pull_from_start(*generation, true);
                return;
            }
            ServerFailure::Refused(_)
            | ServerFailure::NoReply
            | ServerFailure::BrokeProtocol(_) => {}
        }
        let status = match failure {
            ServerFailure::NoReply => SyncStatus::Offline,
            ServerFailure::Refused(_) | ServerFailure::BrokeProtocol(_) => SyncStatus::Unavailable,
        };
        self.end_round(status);
    }

    pub(super) const fn syncing_access(&self) -> &SyncAccess {
        self.access
            .as_ref()
            .expect("the rounds pull and push only once connected")
    }

    pub(super) fn take_key_store_answer(&mut self, answer: KeyStoreAnswer) {
        if !matches!(self.state, RoundState::Connecting | RoundState::Leaving) {
            return;
        }
        let outcome = self
            .joining
            .take_key_store_answer(answer, &mut *self.sources);
        self.follow_joining(outcome);
    }

    /// Takes the answer to the last [`RoundStep::Account`].
    pub fn take_account_answer(&mut self, answer: ServerAnswer<AccountReply>) {
        if !matches!(self.state, RoundState::Connecting | RoundState::Leaving) {
            return;
        }
        let failure = answer.as_ref().err().cloned();
        let outcome = self.joining.take_account_answer(answer, &mut *self.sources);
        if matches!(outcome, JoinOutcome::Failed(_)) {
            self.progress.server_failure = failure;
        }
        self.follow_joining(outcome);
    }

    pub(super) fn follow_joining(&mut self, outcome: JoinOutcome) {
        match outcome {
            JoinOutcome::Next(step) => {
                let step = match step {
                    JoinStep::KeyStore(request) => RoundStep::Tell(ToApp::AskKeyStore(request)),
                    JoinStep::PartWork(work @ SyncPartWork::JoinLibrary(_)) => {
                        self.tell_status(SyncStatus::Syncing);
                        RoundStep::RunPartWork(work)
                    }
                    JoinStep::PartWork(work) => RoundStep::RunPartWork(work),
                    JoinStep::Account(request) => RoundStep::Account(request),
                };
                self.steps.push_back(step);
            }
            JoinOutcome::Connected(connected) => {
                self.access = Some(connected.access);
                if connected.joined {
                    self.starter = connected.starter;
                }
                self.left_library = connected.left_library;
                self.read_cursor();
            }
            JoinOutcome::Left => {
                self.left_library = None;
                self.end_round(SyncStatus::UpToDate);
            }
            JoinOutcome::Failed(status) => {
                if !matches!(self.state, RoundState::Leaving) {
                    self.access = None;
                }
                self.end_round(status);
            }
        }
    }

    pub(super) fn push_ended(&mut self) {
        match self.left_library {
            Some(left) => {
                self.state = RoundState::Leaving;
                let outcome = self.joining.leave(left);
                self.follow_joining(outcome);
            }
            None => self.end_round(SyncStatus::UpToDate),
        }
    }
}
