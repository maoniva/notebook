use notebook_sync_contract::SyncStatus;
use sync_protocol::{ErrorReply, LibraryId, ServerAnswer, ServerFailure, SignedIn};

use super::{JoinOutcome, JoinState, JoinStep, Joining, failed};
use crate::account::{AccountReply, AccountRequest};
use crate::key_items::delete_library_key;

impl Joining {
    /// Deletes the younger library `library` from the server, then its key from the key store, then forgets it.
    pub fn leave(&mut self, library: LibraryId) -> JoinOutcome {
        self.state = JoinState::LeaveAskingChallenge(library);
        JoinOutcome::Next(JoinStep::Account(AccountRequest::Challenge(
            library,
            self.challenge_request(),
        )))
    }

    pub(super) fn take_leaving_answer(
        &mut self,
        state: JoinState,
        answer: ServerAnswer<AccountReply>,
    ) -> JoinOutcome {
        match (state, answer) {
            (JoinState::LeaveAskingChallenge(library), Ok(AccountReply::Challenge(challenge))) => {
                self.state = JoinState::LeaveSigningIn(library);
                JoinOutcome::Next(JoinStep::Account(AccountRequest::Session(
                    library,
                    self.session_request(library, &challenge.nonce),
                )))
            }
            (JoinState::LeaveSigningIn(library), Ok(AccountReply::Session(session))) => {
                self.state = JoinState::LeaveDeleting(library);
                JoinOutcome::Next(JoinStep::Account(AccountRequest::DeleteLibrary(SignedIn {
                    library,
                    token: session.token,
                })))
            }
            (JoinState::LeaveDeleting(library), Ok(AccountReply::Deleted))
            | (
                JoinState::LeaveAskingChallenge(library) | JoinState::LeaveDeleting(library),
                Err(ServerFailure::Refused(ErrorReply::NotFound)),
            )
            | (
                JoinState::LeaveSigningIn(library),
                Err(ServerFailure::Refused(ErrorReply::NotFound | ErrorReply::NotLinked)),
            ) => {
                self.state = JoinState::LeaveDeletingKey;
                delete_library_key(library)
            }
            (_, Ok(_)) => JoinOutcome::Failed(SyncStatus::Unavailable),
            (_, other) => failed(&other),
        }
    }
}
