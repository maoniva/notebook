use notebook_sync_contract::{KeyStore, KeyStoreRequest, SyncStatus};
use sync_protocol::{
    AdmissionCounter, ChallengeNonce, ClaimRequest, DeviceRegistration, ErrorReply, LibraryId,
    LibraryKey, SealingRoot, ServerAnswer, ServerFailure, SessionReply, SessionRequest, SignedIn,
    auth_message,
};

use super::{JoinOutcome, JoinState, JoinStep, Joining, Target, failed};
use crate::account::{AccountReply, AccountRequest};
use crate::key_items::{key_item, new_library_id, proof};
use crate::part_work::SyncPartWork;
use crate::sources::EngineSources;
use crate::sync_tables::{JoinedLibrary, StoredSession};

impl Joining {
    pub(super) fn start_library(&mut self, sources: &mut dyn EngineSources) -> JoinOutcome {
        let library = new_library_id(sources);
        let mut key = [0; 16];
        sources.fill_random(&mut key);
        let key = LibraryKey::new(key);
        self.state = JoinState::WritingLibraryKey(library, key);
        JoinOutcome::Next(JoinStep::KeyStore(KeyStoreRequest::Write {
            store: KeyStore::LibraryKeys,
            account: library.to_text(),
            value: key_item(key.bytes()),
        }))
    }

    pub(super) fn claim(
        &mut self,
        library: LibraryId,
        key: LibraryKey,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        self.state = JoinState::Claiming(library, key);
        let request = ClaimRequest {
            device: self.registration(library, &key, sources),
            verifier: proof(library, &key, AdmissionCounter::SMALLEST).verifier(),
        };
        JoinOutcome::Next(JoinStep::Account(AccountRequest::Claim(library, request)))
    }

    pub(super) fn registration(
        &self,
        library: LibraryId,
        key: &LibraryKey,
        sources: &mut dyn EngineSources,
    ) -> DeviceRegistration {
        let device_key = self.device_key();
        let mut nonce = [0; 12];
        sources.fill_random(&mut nonce);
        DeviceRegistration {
            device_id: device_key.device_id(),
            label: device_key.label(&SealingRoot::derive(key, library).device_subkey(), nonce),
            sign_pub: device_key.sign_pub(),
        }
    }

    pub(super) fn take_claim_answer(
        &mut self,
        library: LibraryId,
        key: LibraryKey,
        answer: ServerAnswer<AccountReply>,
    ) -> JoinOutcome {
        let current = self
            .row
            .library
            .filter(|_| self.row.device == Some(self.device_key().device_id()));
        let target = Target {
            library,
            key,
            joins: true,
            left_library: self.left_for(current, library),
            generation: None,
        };
        match answer {
            Ok(AccountReply::Library(reply)) => {
                self.unclaimed = None;
                self.ask_challenge(Target {
                    generation: Some(reply.generation),
                    ..target
                })
            }
            Err(ServerFailure::Refused(ErrorReply::LibraryExists)) => {
                self.unclaimed = None;
                self.ask_challenge(target)
            }
            Err(ServerFailure::Refused(ErrorReply::NotFound)) => {
                self.unclaimed = None;
                self.library_gone(library)
            }
            other => failed(&other),
        }
    }

    pub(super) fn session_request(
        &self,
        library: LibraryId,
        nonce: &ChallengeNonce,
    ) -> SessionRequest {
        let device_key = self.device_key();
        SessionRequest {
            device_id: device_key.device_id(),
            nonce: *nonce,
            signature: device_key.sign(&auth_message(library, nonce)),
        }
    }

    pub(super) fn signed_in(&mut self, target: Target, reply: SessionReply) -> JoinOutcome {
        self.session_refused = false;
        let session = StoredSession {
            token: reply.token,
            expires: reply.expires_at,
        };
        if !target.joins {
            self.state = JoinState::WritingSession(target, session);
            return JoinOutcome::Next(JoinStep::PartWork(SyncPartWork::WriteSession(session)));
        }
        if target.generation.is_some() {
            return self.point_file(target, session);
        }
        self.state = JoinState::Preparing(target, session);
        JoinOutcome::Next(JoinStep::Account(AccountRequest::Prepare(SignedIn {
            library: target.library,
            token: session.token,
        })))
    }

    pub(super) fn point_file(&mut self, target: Target, session: StoredSession) -> JoinOutcome {
        let Some(generation) = target.generation else {
            return JoinOutcome::Failed(SyncStatus::Unavailable);
        };
        self.state = JoinState::PointingFile(target, session);
        JoinOutcome::Next(JoinStep::PartWork(SyncPartWork::JoinLibrary(
            JoinedLibrary {
                library: target.library,
                device: self.device_key().device_id(),
                generation,
                session,
                left_library: target.left_library,
            },
        )))
    }
}
