use notebook_model::NotebookId;
use notebook_sync_contract::{KeyStore, KeyStoreAnswer, KeyStoreRequest, SyncStatus};
use sync_protocol::{
    AdmissionCounter, ChallengeRequest, DeviceKey, ErrorReply, Generation, LibraryId, LibraryKey,
    ServerAnswer, ServerFailure, SignedIn, Writer,
};

use crate::access::SyncAccess;
use crate::account::{AccountReply, AccountRequest};
use crate::key_items::{delete_library_key, device_key_of, key_item, library_key_of};
use crate::part_work::{PartWorkAnswer, SyncPartWork};
use crate::sources::EngineSources;
use crate::sync_tables::{StoredSession, SyncLibraryRow};

mod admission;
mod leaving;
mod starting;

/// The account of the device key's item in the device key store.
pub const DEVICE_KEY_ACCOUNT: &str = "device";

/// How long before a session expires the device signs in again: a day.
pub const SESSION_RENEWED_BEFORE_MILLISECONDS: u64 = 86_400_000;

/// What joining wants done next.
#[derive(Debug)]
pub enum JoinStep {
    /// Ask the host's key store, through the app.
    KeyStore(KeyStoreRequest),
    /// Run part work.
    PartWork(SyncPartWork),
    /// Ask the server.
    Account(AccountRequest),
}

/// Where a step of joining leads.
#[derive(Debug)]
pub enum JoinOutcome {
    /// Another step.
    Next(JoinStep),
    /// The device is signed in to the oldest library, and the file points at it.
    Connected(Connected),
    /// The younger library is deleted and its key gone.
    Left,
    /// Joining stopped, with the status to tell; it starts again at the next round.
    Failed(SyncStatus),
}

/// A device signed in to its library.
#[derive(Debug)]
pub struct Connected {
    /// What the rounds sync with.
    pub access: SyncAccess,
    /// Whether the device has just joined this library, so the round pulls everything into a file pointed at it.
    pub joined: bool,
    /// The device's untouched starter notebook, found as it joined.
    pub starter: Option<NotebookId>,
    /// A younger library to delete, with its key, once the change queue is empty.
    pub left_library: Option<LibraryId>,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    library: LibraryId,
    key: LibraryKey,
    joins: bool,
    left_library: Option<LibraryId>,
    generation: Option<Generation>,
}

#[derive(Clone, Copy, Debug)]
struct Admission {
    counter: AdmissionCounter,
    tried_again: bool,
}

#[derive(Clone, Copy, Debug)]
enum JoinState {
    Idle,
    ReadingDeviceKey,
    WritingDeviceKey([u8; 32]),
    ReadingSyncLibrary,
    ReadingLibraryKeys,
    DeletingUnclaimedKey(LibraryId),
    WritingLibraryKey(LibraryId, LibraryKey),
    Claiming(LibraryId, LibraryKey),
    AskingChallenge(Target),
    SigningIn(Target),
    ReadingCounter {
        target: Target,
        refused_at: Option<AdmissionCounter>,
    },
    Admitting {
        target: Target,
        admission: Admission,
    },
    Preparing(Target, StoredSession),
    PointingFile(Target, StoredSession),
    WritingSession(Target, StoredSession),
    DeletingGoneKey(LibraryId),
    LeaveAskingChallenge(LibraryId),
    LeaveSigningIn(LibraryId),
    LeaveDeleting(LibraryId),
    LeaveDeletingKey,
    LeaveForgetting,
}

/// Joining as a state machine: the device key, starting a library, settling on the oldest library in the key store,
/// admission, signing in, pointing the file at the library, leaving a younger one, and a library that is gone
/// (`docs/design/sync.md`, "Joining").
#[derive(Debug)]
pub struct Joining {
    device_key: Option<DeviceKey>,
    row: SyncLibraryRow,
    keys: Vec<(LibraryId, LibraryKey)>,
    skipped: Vec<LibraryId>,
    unclaimed: Option<(LibraryId, LibraryKey)>,
    session_refused: bool,
    state: JoinState,
}

impl Default for Joining {
    fn default() -> Self {
        Self {
            device_key: None,
            row: SyncLibraryRow::default(),
            keys: Vec::new(),
            skipped: Vec::new(),
            unclaimed: None,
            session_refused: false,
            state: JoinState::Idle,
        }
    }
}

impl Joining {
    /// Starts from the key store and the file, as at launch and at each return to the front: the device signs in to
    /// the oldest library, joining it when it is on another, or starts one when the key store holds none.
    pub fn connect(&mut self) -> JoinOutcome {
        self.skipped.clear();
        if self.device_key.is_none() {
            self.state = JoinState::ReadingDeviceKey;
            return JoinOutcome::Next(JoinStep::KeyStore(KeyStoreRequest::ReadEvery(
                KeyStore::DeviceKey,
            )));
        }
        self.read_sync_library()
    }

    /// Connects again without the stored session, which the server refused.
    pub fn sign_in_again(&mut self) -> JoinOutcome {
        self.session_refused = true;
        self.connect()
    }

    /// Deletes the key of `library`, which the server says is gone, and connects again: to the oldest library in the
    /// key store, or to a new one.
    pub fn library_gone(&mut self, library: LibraryId) -> JoinOutcome {
        self.state = JoinState::DeletingGoneKey(library);
        delete_library_key(library)
    }

    const fn read_sync_library(&mut self) -> JoinOutcome {
        self.state = JoinState::ReadingSyncLibrary;
        JoinOutcome::Next(JoinStep::PartWork(SyncPartWork::ReadSyncLibrary))
    }

    const fn read_library_keys(&mut self) -> JoinOutcome {
        self.state = JoinState::ReadingLibraryKeys;
        JoinOutcome::Next(JoinStep::KeyStore(KeyStoreRequest::ReadEvery(
            KeyStore::LibraryKeys,
        )))
    }

    fn device_key(&self) -> DeviceKey {
        self.device_key
            .clone()
            .expect("joining reads the device key before anything that needs it")
    }

    fn challenge_request(&self) -> ChallengeRequest {
        ChallengeRequest {
            device_id: self.device_key().device_id(),
        }
    }

    /// Takes the key store's answer to the last [`JoinStep::KeyStore`].
    pub fn take_key_store_answer(
        &mut self,
        answer: KeyStoreAnswer,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        let state = std::mem::replace(&mut self.state, JoinState::Idle);
        match (state, answer) {
            (JoinState::ReadingDeviceKey | JoinState::WritingDeviceKey(_), answer) => {
                self.take_device_key_answer(state, answer, sources)
            }
            (JoinState::ReadingLibraryKeys, KeyStoreAnswer::Read(items)) => {
                self.keys = items
                    .iter()
                    .filter_map(|(account, value)| {
                        Some((LibraryId::parse(account)?, library_key_of(value)?))
                    })
                    .collect();
                self.choose(sources)
            }
            (JoinState::WritingLibraryKey(library, key), KeyStoreAnswer::Written) => {
                self.unclaimed = Some((library, key));
                self.claim(library, key, sources)
            }
            (JoinState::WritingLibraryKey(library, _), KeyStoreAnswer::AlreadyThere(value)) => {
                match library_key_of(&value) {
                    Some(key) => {
                        self.unclaimed = Some((library, key));
                        self.claim(library, key, sources)
                    }
                    None => JoinOutcome::Failed(SyncStatus::Unavailable),
                }
            }
            (JoinState::DeletingUnclaimedKey(library), KeyStoreAnswer::Deleted) => {
                self.unclaimed = None;
                self.keys.retain(|(held, _)| *held != library);
                self.choose(sources)
            }
            (JoinState::DeletingGoneKey(library), KeyStoreAnswer::Deleted) => {
                self.keys.retain(|(held, _)| *held != library);
                self.read_library_keys()
            }
            (JoinState::LeaveDeletingKey, KeyStoreAnswer::Deleted) => {
                self.state = JoinState::LeaveForgetting;
                JoinOutcome::Next(JoinStep::PartWork(SyncPartWork::ForgetLeftLibrary))
            }
            _ => JoinOutcome::Failed(SyncStatus::Unavailable),
        }
    }

    fn take_device_key_answer(
        &mut self,
        state: JoinState,
        answer: KeyStoreAnswer,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        let device_key = match (state, answer) {
            (JoinState::ReadingDeviceKey, KeyStoreAnswer::Read(items)) => {
                let stored = items
                    .iter()
                    .find(|(account, _)| account == DEVICE_KEY_ACCOUNT)
                    .and_then(|(_, value)| device_key_of(value));
                let Some(stored) = stored else {
                    return self.make_device_key(sources);
                };
                Some(stored)
            }
            (JoinState::WritingDeviceKey(scalar), KeyStoreAnswer::Written) => {
                DeviceKey::from_scalar(scalar)
            }
            (JoinState::WritingDeviceKey(_), KeyStoreAnswer::AlreadyThere(value)) => {
                device_key_of(&value)
            }
            _ => None,
        };
        device_key.map_or(JoinOutcome::Failed(SyncStatus::Unavailable), |device_key| {
            self.take_device_key(device_key)
        })
    }

    fn take_device_key(&mut self, device_key: DeviceKey) -> JoinOutcome {
        self.device_key = Some(device_key);
        self.read_sync_library()
    }

    fn make_device_key(&mut self, sources: &mut dyn EngineSources) -> JoinOutcome {
        let scalar = loop {
            let mut scalar = [0; 32];
            sources.fill_random(&mut scalar);
            if DeviceKey::from_scalar(scalar).is_some() {
                break scalar;
            }
        };
        self.state = JoinState::WritingDeviceKey(scalar);
        JoinOutcome::Next(JoinStep::KeyStore(KeyStoreRequest::Write {
            store: KeyStore::DeviceKey,
            account: DEVICE_KEY_ACCOUNT.to_owned(),
            value: key_item(&scalar),
        }))
    }

    /// Takes the answer to the last [`JoinStep::PartWork`].
    pub fn take_part_work_answer(&mut self, answer: PartWorkAnswer) -> JoinOutcome {
        let state = std::mem::replace(&mut self.state, JoinState::Idle);
        match (state, answer) {
            (JoinState::ReadingSyncLibrary, PartWorkAnswer::SyncLibrary(row)) => {
                self.row = row;
                self.read_library_keys()
            }
            (JoinState::PointingFile(target, session), PartWorkAnswer::Joined { starter }) => {
                self.row = SyncLibraryRow {
                    library: Some(target.library),
                    device: Some(self.device_key().device_id()),
                    session: Some(session),
                    left_library: target.left_library,
                };
                self.connected(target, session, starter)
            }
            (JoinState::WritingSession(target, session), PartWorkAnswer::Done) => {
                self.row.session = Some(session);
                self.connected(target, session, None)
            }
            (JoinState::LeaveForgetting, PartWorkAnswer::Done) => {
                self.row.left_library = None;
                JoinOutcome::Left
            }
            _ => JoinOutcome::Failed(SyncStatus::Unavailable),
        }
    }

    fn connected(
        &self,
        target: Target,
        session: StoredSession,
        starter: Option<NotebookId>,
    ) -> JoinOutcome {
        let device_id = self.device_key().device_id();
        let writer = Writer::parse(&device_id.to_text()).expect("a device id is a writer's name");
        JoinOutcome::Connected(Connected {
            access: SyncAccess::new(
                SignedIn {
                    library: target.library,
                    token: session.token,
                },
                &target.key,
                writer,
            ),
            joined: target.joins,
            starter,
            left_library: target.left_library,
        })
    }

    fn choose(&mut self, sources: &mut dyn EngineSources) -> JoinOutcome {
        let device = self.device_key().device_id();
        let current = self.row.library.filter(|_| self.row.device == Some(device));
        let oldest = self
            .keys
            .iter()
            .copied()
            .filter(|(library, _)| !self.skipped.contains(library))
            .min_by_key(|(library, _)| *library);
        if let Some((unclaimed, _)) = self.unclaimed
            && oldest.is_some_and(|(library, _)| library != unclaimed)
        {
            self.state = JoinState::DeletingUnclaimedKey(unclaimed);
            return delete_library_key(unclaimed);
        }
        let Some((library, key)) = oldest.or(self.unclaimed) else {
            return self.start_library(sources);
        };
        if self.unclaimed.is_some() {
            return self.claim(library, key, sources);
        }
        if current == Some(library) {
            let target = Target {
                library,
                key,
                joins: false,
                left_library: self.row.left_library,
                generation: None,
            };
            let now = sources.now().get();
            let fresh = self.row.session.filter(|session| {
                !self.session_refused
                    && now.saturating_add(SESSION_RENEWED_BEFORE_MILLISECONDS)
                        < session.expires.get()
            });
            if let Some(session) = fresh {
                return self.connected(target, session, None);
            }
            return self.ask_challenge(target);
        }
        let target = Target {
            library,
            key,
            joins: true,
            left_library: self.left_for(current, library),
            generation: None,
        };
        self.ask_challenge(target)
    }

    fn left_for(&self, current: Option<LibraryId>, joined: LibraryId) -> Option<LibraryId> {
        current.filter(|current| {
            *current != joined && self.keys.iter().any(|(library, _)| library == current)
        })
    }

    fn ask_challenge(&mut self, target: Target) -> JoinOutcome {
        self.state = JoinState::AskingChallenge(target);
        JoinOutcome::Next(JoinStep::Account(AccountRequest::Challenge(
            target.library,
            self.challenge_request(),
        )))
    }

    /// Takes the server's answer to the last [`JoinStep::Account`].
    pub fn take_account_answer(
        &mut self,
        answer: ServerAnswer<AccountReply>,
        sources: &mut dyn EngineSources,
    ) -> JoinOutcome {
        let state = std::mem::replace(&mut self.state, JoinState::Idle);
        match state {
            JoinState::Claiming(library, key) => self.take_claim_answer(library, key, answer),
            JoinState::AskingChallenge(target) => match answer {
                Ok(AccountReply::Challenge(challenge)) => {
                    self.state = JoinState::SigningIn(target);
                    JoinOutcome::Next(JoinStep::Account(AccountRequest::Session(
                        target.library,
                        self.session_request(target.library, &challenge.nonce),
                    )))
                }
                Err(ServerFailure::Refused(ErrorReply::NotFound)) => self.refused(target, sources),
                other => failed(&other),
            },
            JoinState::SigningIn(target) => match answer {
                Ok(AccountReply::Session(session)) => self.signed_in(target, session),
                Err(ServerFailure::Refused(ErrorReply::NotLinked)) => {
                    self.read_counter(target, None)
                }
                Err(ServerFailure::Refused(ErrorReply::NotFound)) => self.refused(target, sources),
                other => failed(&other),
            },
            JoinState::ReadingCounter { .. } | JoinState::Admitting { .. } => {
                self.take_admission_answer(state, answer, sources)
            }
            JoinState::Preparing(target, session) => match answer {
                Ok(AccountReply::Prepared(prepared)) => self.point_file(
                    Target {
                        generation: Some(prepared.generation),
                        ..target
                    },
                    session,
                ),
                other => failed(&other),
            },
            JoinState::LeaveAskingChallenge(_)
            | JoinState::LeaveSigningIn(_)
            | JoinState::LeaveDeleting(_) => self.take_leaving_answer(state, answer),
            _ => JoinOutcome::Failed(SyncStatus::Unavailable),
        }
    }
}

const fn failed(answer: &ServerAnswer<AccountReply>) -> JoinOutcome {
    match answer {
        Err(ServerFailure::NoReply) => JoinOutcome::Failed(SyncStatus::Offline),
        _ => JoinOutcome::Failed(SyncStatus::Unavailable),
    }
}
