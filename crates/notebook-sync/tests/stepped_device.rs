use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use notebook_store::{PartWorkSender, RequestNumber, Storage, StorageAnswer, StorageRequest};
use notebook_sync::{
    AccountRequest, EngineSources, RoundEnding, RoundStep, SyncPartWork, SyncRounds,
};
use notebook_sync_contract::{
    KeyStore, KeyStoreAnswer, KeyStoreRequest, SecretBytes, ToApp, ToEngine,
};
use notebook_test_support::sync_harness::{HARNESS_START, HarnessSources};
use sync_protocol::{LibraryId, SyncServer, Timestamp};

use crate::opened_library::opened;

/// A key store in memory whose items a test reads and sets by hand: the library keys, shared between devices by
/// copying, and the device key.
#[derive(Clone, Debug, Default)]
pub struct FakeKeyStore {
    pub library_keys: BTreeMap<String, Vec<u8>>,
    pub device_keys: BTreeMap<String, Vec<u8>>,
    /// A value another device writes under the account of the next library key this device writes, just before it.
    pub written_first_by_another: Option<Vec<u8>>,
}

impl FakeKeyStore {
    /// The key store of another device of the same person: the same library keys, and no device key.
    pub fn another_device(&self) -> Self {
        Self {
            library_keys: self.library_keys.clone(),
            ..Self::default()
        }
    }

    const fn items(&mut self, store: KeyStore) -> &mut BTreeMap<String, Vec<u8>> {
        match store {
            KeyStore::LibraryKeys => &mut self.library_keys,
            KeyStore::DeviceKey => &mut self.device_keys,
        }
    }

    fn answer(&mut self, request: KeyStoreRequest) -> KeyStoreAnswer {
        match request {
            KeyStoreRequest::ReadEvery(store) => KeyStoreAnswer::Read(
                self.items(store)
                    .iter()
                    .map(|(account, value)| (account.clone(), SecretBytes(value.clone())))
                    .collect(),
            ),
            KeyStoreRequest::Write {
                store,
                account,
                value,
            } => {
                if store == KeyStore::LibraryKeys
                    && let Some(theirs) = self.written_first_by_another.take()
                {
                    self.library_keys.insert(account.clone(), theirs);
                }
                if let Some(held) = self.items(store).get(&account) {
                    KeyStoreAnswer::AlreadyThere(SecretBytes(held.clone()))
                } else {
                    self.items(store).insert(account, value.0);
                    KeyStoreAnswer::Written
                }
            }
            KeyStoreRequest::Delete { store, account } => {
                self.items(store).remove(&account);
                KeyStoreAnswer::Deleted
            }
        }
    }
}

/// A request of the engine as a test reads it: a key store request, with a written value as its form byte and
/// length, an account request by its kind and library, or the kind of a piece of part work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    ReadEvery(KeyStore),
    Write {
        store: KeyStore,
        account: String,
        form: u8,
        length: usize,
    },
    Delete {
        store: KeyStore,
        account: String,
    },
    Claim(LibraryId),
    ReadAdmissionCounter(LibraryId),
    Admit(LibraryId),
    Challenge(LibraryId),
    Session(LibraryId),
    Prepare(LibraryId),
    DeleteLibrary(LibraryId),
    PartWork(String),
}

impl Asked {
    fn of_key_store(request: &KeyStoreRequest) -> Self {
        match request {
            KeyStoreRequest::ReadEvery(store) => Self::ReadEvery(*store),
            KeyStoreRequest::Write {
                store,
                account,
                value,
            } => Self::Write {
                store: *store,
                account: account.clone(),
                form: value.0.first().copied().unwrap_or_default(),
                length: value.0.len(),
            },
            KeyStoreRequest::Delete { store, account } => Self::Delete {
                store: *store,
                account: account.clone(),
            },
        }
    }

    const fn of_account(request: &AccountRequest) -> Self {
        match request {
            AccountRequest::Claim(library, _) => Self::Claim(*library),
            AccountRequest::ReadAdmissionCounter(library) => Self::ReadAdmissionCounter(*library),
            AccountRequest::Admit(library, _) => Self::Admit(*library),
            AccountRequest::Challenge(library, _) => Self::Challenge(*library),
            AccountRequest::Session(library, _) => Self::Session(*library),
            AccountRequest::Prepare(signed) => Self::Prepare(signed.library),
            AccountRequest::DeleteLibrary(signed) => Self::DeleteLibrary(signed.library),
        }
    }

    fn of_part_work(work: &SyncPartWork) -> Self {
        let named = format!("{work:?}");
        let kind = named
            .split(|letter: char| !letter.is_alphanumeric())
            .next()
            .unwrap_or_default();
        Self::PartWork(kind.to_owned())
    }

    pub const fn is_account(&self) -> bool {
        matches!(
            self,
            Self::Claim(_)
                | Self::ReadAdmissionCounter(_)
                | Self::Admit(_)
                | Self::Challenge(_)
                | Self::Session(_)
                | Self::Prepare(_)
                | Self::DeleteLibrary(_)
        )
    }

    pub const fn is_key_store(&self) -> bool {
        matches!(
            self,
            Self::ReadEvery(_) | Self::Write { .. } | Self::Delete { .. }
        )
    }
}

struct DeviceClock(Arc<AtomicU64>, HarnessSources);

impl EngineSources for DeviceClock {
    fn now(&mut self) -> Timestamp {
        Timestamp::new(self.0.load(Ordering::Relaxed)).unwrap_or_default()
    }

    fn fill_random(&mut self, bytes: &mut [u8]) {
        self.1.fill_random(bytes);
    }
}

/// One device's [`SyncRounds`], launched on a library file and stepped by the test, which answers each step from a
/// [`FakeKeyStore`], the file's storage thread and a server, and keeps what the rounds asked.
pub struct SteppedDevice {
    rounds: SyncRounds,
    clock: Arc<AtomicU64>,
    storage: Storage,
    part_work: PartWorkSender,
    pub key_store: FakeKeyStore,
    pub asked: Vec<Asked>,
    next_request: u64,
}

impl SteppedDevice {
    /// The device whose seed is `seed`, launched on `library_file` with `key_store` and brought to the front; its clock
    /// reads the harness's start and `seed` in milliseconds.
    pub fn launch(library_file: &Path, key_store: FakeKeyStore, seed: u8) -> Self {
        let clock = Arc::new(AtomicU64::new(HARNESS_START + u64::from(seed)));
        let mut rounds = SyncRounds::new(DeviceClock(
            Arc::clone(&clock),
            HarnessSources::of_device(seed),
        ));
        rounds.take_message(ToEngine::Foreground);
        let (storage, part_work) = opened(library_file);
        Self {
            rounds,
            clock,
            storage,
            part_work,
            key_store,
            asked: Vec::new(),
            next_request: 1,
        }
    }

    /// Closes the library file, and gives back the key store.
    pub fn close(self) -> FakeKeyStore {
        self.storage
            .send(RequestNumber(u64::MAX), StorageRequest::Close)
            .expect("the storage thread runs");
        assert!(matches!(
            self.storage.wait_for_reply().map(|reply| reply.answer),
            Some(Ok(StorageAnswer::Closed))
        ));
        self.key_store
    }

    /// Stops as at a crash: the library file is left as it is, and the key store is given back.
    pub fn crash(self) -> FakeKeyStore {
        self.key_store
    }

    /// Sets the device's clock.
    pub fn set_clock(&self, milliseconds: u64) {
        self.clock.store(milliseconds, Ordering::Relaxed);
    }

    /// The library the device is signed in to, once it is.
    pub fn library(&self) -> Option<LibraryId> {
        self.rounds.signed_in().map(|signed| signed.library)
    }

    /// The account requests the rounds asked, in order, since the asked requests were last cleared.
    pub fn account_requests(&self) -> Vec<Asked> {
        self.asked
            .iter()
            .filter(|asked| asked.is_account())
            .cloned()
            .collect()
    }

    /// The key store requests the rounds asked, in order.
    pub fn key_store_requests(&self) -> Vec<Asked> {
        self.asked
            .iter()
            .filter(|asked| asked.is_key_store())
            .cloned()
            .collect()
    }

    /// Runs a round against `server` until the rounds rest, and says how it ended.
    pub fn round(&mut self, server: &mut dyn SyncServer) -> RoundEnding {
        self.round_until(server, |_| false);
        self.rounds
            .take_round_ending()
            .expect("a round that rests has ended")
    }

    /// Runs a round against `server` until the rounds rest, or until they want to ask what `stops` picks, which is
    /// not asked: the device stops there, as at a crash. Says whether it stopped.
    pub fn round_until(
        &mut self,
        server: &mut dyn SyncServer,
        stops: impl Fn(&Asked) -> bool,
    ) -> bool {
        self.rounds.want_round();
        loop {
            let step = self.rounds.next_step();
            let asked = match &step {
                RoundStep::Account(request) => Some(Asked::of_account(request)),
                RoundStep::RunPartWork(work) => Some(Asked::of_part_work(work)),
                RoundStep::Tell(ToApp::AskKeyStore(request)) => Some(Asked::of_key_store(request)),
                _ => None,
            };
            if let Some(asked) = asked {
                if stops(&asked) {
                    return true;
                }
                self.asked.push(asked);
            }
            match step {
                RoundStep::Pull(signed, request) => {
                    let answer = server.pull(signed, &request);
                    self.rounds.take_pull_answer(answer);
                }
                RoundStep::Push(signed, request) => {
                    let answer = server.push(signed, &request);
                    self.rounds.take_push_answer(answer);
                }
                RoundStep::Account(request) => {
                    let answer = request.ask(server);
                    self.rounds.take_account_answer(answer);
                }
                RoundStep::RunPartWork(work) => {
                    let answer = crate::opened_library::run(&self.part_work, work);
                    self.rounds.take_part_work_answer(answer);
                }
                RoundStep::Tell(message) => self.tell(message),
                RoundStep::Wait => panic!("the rounds wait, though every step is answered"),
                RoundStep::Rest => return false,
            }
        }
    }

    fn tell(&mut self, message: ToApp) {
        match message {
            ToApp::AskKeyStore(request) => {
                let answer = self.key_store.answer(request);
                self.rounds.take_message(ToEngine::KeyStoreAnswered(answer));
            }
            ToApp::RemoteChange {
                change,
                remote_change,
            } => {
                let number = RequestNumber(self.next_request);
                self.next_request += 1;
                self.storage
                    .send(
                        number,
                        StorageRequest::ApplyRemoteChange(Box::new(remote_change)),
                    )
                    .expect("the storage thread runs");
                let refused = match self.storage.wait_for_reply().map(|reply| reply.answer) {
                    Some(Ok(StorageAnswer::RemoteChangeWritten(written))) => written.refused,
                    other => panic!("the remote change is not written: {other:?}"),
                };
                self.rounds
                    .take_message(ToEngine::ChangeApplied { change, refused });
            }
            ToApp::Status(_) => {}
        }
    }
}
