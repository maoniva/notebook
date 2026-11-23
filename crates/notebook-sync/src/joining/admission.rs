use notebook_sync_contract::SyncStatus;
use sync_protocol::{AdmissionCounter, AdmissionRequest, ErrorReply, ServerAnswer, ServerFailure};

use super::{Admission, JoinOutcome, JoinState, JoinStep, Joining, Target, failed};
use crate::account::{AccountReply, AccountRequest};
use crate::key_items::proof;
use crate::sources::EngineSources;

impl Joining {
    pub(super) const fn read_counter(
        &mut self,
        target: Target,
        refused_at: Option<AdmissionCounter>,
    ) -> JoinOutcome {
        self.state = JoinState::ReadingCounter { target, refused_at };
        JoinOutcome::Next(JoinStep::Account(AccountRequest::ReadAdmissionCounter(
            target.library,
        )))
    }

    pub(super) fn take_admission_answer(
        &mut self,
        state: JoinState,
        answer: ServerAnswer<AccountReply>,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        match (state, answer) {
            (
                JoinState::ReadingCounter { target, refused_at },
                Ok(AccountReply::AdmissionCounter(reply)),
            ) if refused_at != Some(reply.counter) => {
                let admission = Admission {
                    counter: reply.counter,
                    tried_again: refused_at.is_some(),
                };
                self.admit(target, admission, sources)
            }
            (JoinState::Admitting { target, .. }, Ok(AccountReply::AdmissionCounter(_))) => {
                self.ask_challenge(target)
            }
            (
                JoinState::Admitting {
                    target,
                    admission:
                        Admission {
                            counter,
                            tried_again: false,
                        },
                },
                Err(ServerFailure::Refused(ErrorReply::NotFound)),
            ) => self.read_counter(target, Some(counter)),
            (
                JoinState::ReadingCounter { target, .. },
                Ok(AccountReply::AdmissionCounter(_))
                | Err(ServerFailure::Refused(ErrorReply::NotFound)),
            )
            | (
                JoinState::Admitting { target, .. },
                Err(ServerFailure::Refused(ErrorReply::NotFound)),
            ) => self.refused(target, sources),
            (_, Ok(_)) => JoinOutcome::Failed(SyncStatus::Unavailable),
            (_, other) => failed(&other),
        }
    }

    fn admit(
        &mut self,
        target: Target,
        admission: Admission,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        let Some(next) = admission.counter.next() else {
            return JoinOutcome::Failed(SyncStatus::Unavailable);
        };
        let request = AdmissionRequest {
            device: self.registration(target.library, &target.key, sources),
            proof: proof(target.library, &target.key, admission.counter),
            next_verifier: proof(target.library, &target.key, next).verifier(),
        };
        self.state = JoinState::Admitting { target, admission };
        JoinOutcome::Next(JoinStep::Account(AccountRequest::Admit(
            target.library,
            request,
        )))
    }

    pub(super) fn refused(
        &mut self,
        target: Target,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        if !target.joins {
            return self.library_gone(target.library);
        }
        self.skipped.push(target.library);
        self.choose(sources)
    }
}
