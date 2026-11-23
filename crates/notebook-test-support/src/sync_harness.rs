use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};

use notebook_store::{PartWorkSender, RequestNumber, Storage, StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{
    PushedRecord, RoundStep, SYNC_FILE_PART, SyncAccess, SyncPartWork, SyncPartWorkJob, SyncRounds,
};
use notebook_sync_contract::{
    EngineWake, SyncEngine, SyncEngineEnded, SyncEngineLink, ToApp, ToEngine,
};
use sync_protocol::{
    AdmissionCounter, AdmissionProof, AdmissionRequest, ChallengeRequest, ClaimRequest, DeviceKey,
    DeviceRegistration, LibraryId, LibraryKey, SealingRoot, SessionRequest, SignedIn, SyncServer,
    Timestamp, Writer, auth_message,
};
use sync_test_server::MemoryServer;

/// The library every device of the harness syncs with.
pub const HARNESS_LIBRARY: LibraryId = LibraryId::new([
    0x01, 0x9a, 0x7b, 0x3c, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x99,
]);

/// The library key every device of the harness is given directly.
pub const HARNESS_LIBRARY_KEY: LibraryKey = LibraryKey::new([0x5a; 16]);

const SERVER_START: u64 = 1_800_000_000_000;
const SERVER_SEED: u64 = 153;

/// The in-memory server the devices of a harness sync with, and the library on it.
#[derive(Debug)]
pub struct HarnessServer {
    /// The server.
    pub server: MemoryServer,
    devices: u8,
}

impl Default for HarnessServer {
    fn default() -> Self {
        Self {
            server: MemoryServer::new(
                Timestamp::new(SERVER_START).expect("the harness's time is a timestamp"),
                SERVER_SEED,
            ),
            devices: 0,
        }
    }
}

impl HarnessServer {
    /// Makes the next device and gives its access: the first claims the library and the others are admitted by
    /// the proof of the key, each then signed in.
    ///
    /// # Errors
    ///
    /// Says which request the server refused.
    pub fn join_device(&mut self) -> Result<SyncAccess, String> {
        self.devices += 1;
        let number = self.devices;
        let key = DeviceKey::from_scalar([number; 32]).ok_or("no device key")?;
        let library = HARNESS_LIBRARY;
        if number == 1 {
            let claim = ClaimRequest {
                device: registration(&key),
                verifier: proof(0)?.verifier(),
            };
            self.server
                .claim(library, &claim)
                .map_err(|failure| format!("the claim failed: {failure:?}"))?;
        } else {
            let counter = self
                .server
                .admission_counter(library)
                .map_err(|failure| format!("reading the counter failed: {failure:?}"))?
                .counter
                .get();
            let request = AdmissionRequest {
                device: registration(&key),
                proof: proof(counter)?,
                next_verifier: proof(counter + 1)?.verifier(),
            };
            self.server
                .admit(library, &request)
                .map_err(|failure| format!("the admission failed: {failure:?}"))?;
        }
        let device_id = key.device_id();
        let challenge = self
            .server
            .challenge(library, &ChallengeRequest { device_id })
            .map_err(|failure| format!("the challenge failed: {failure:?}"))?;
        let session = self
            .server
            .session(
                library,
                &SessionRequest {
                    device_id,
                    nonce: challenge.nonce,
                    signature: key.sign(&auth_message(library, &challenge.nonce)),
                },
            )
            .map_err(|failure| format!("signing in failed: {failure:?}"))?;
        let writer = Writer::parse(&format!("device-{number}")).ok_or("no writer")?;
        Ok(SyncAccess::new(
            SignedIn {
                library,
                token: session.token,
            },
            &HARNESS_LIBRARY_KEY,
            writer,
        ))
    }
}

fn proof(counter: u64) -> Result<AdmissionProof, String> {
    let counter = AdmissionCounter::new(counter).ok_or("no admission counter")?;
    Ok(AdmissionProof::derive(
        &HARNESS_LIBRARY_KEY,
        HARNESS_LIBRARY,
        counter,
    ))
}

fn registration(key: &DeviceKey) -> DeviceRegistration {
    let subkey = SealingRoot::derive(&HARNESS_LIBRARY_KEY, HARNESS_LIBRARY).device_subkey();
    DeviceRegistration {
        device_id: key.device_id(),
        label: key.label(&subkey, [7; 12]),
        sign_pub: key.sign_pub(),
    }
}

#[derive(Debug, Default)]
struct Queues {
    to_engine: VecDeque<ToEngine>,
    to_app: VecDeque<ToApp>,
    wake: Option<EngineWake>,
}

#[derive(Debug)]
struct HarnessLink(Arc<Mutex<Queues>>);

impl SyncEngineLink for HarnessLink {
    fn send(&self, message: ToEngine) -> Result<(), SyncEngineEnded> {
        lock(&self.0).to_engine.push_back(message);
        Ok(())
    }

    fn try_receive(&self) -> Option<ToApp> {
        lock(&self.0).to_app.pop_front()
    }

    fn wake_on_message(&self, wake: EngineWake) {
        lock(&self.0).wake = Some(wake.clone());
        wake.wake();
    }
}

fn lock(queues: &Mutex<Queues>) -> std::sync::MutexGuard<'_, Queues> {
    queues.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a round the harness steps stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundEnd {
    /// When the engine rests.
    AtRest,
    /// When the engine would store the bases of a push the server saved: the device crashes there.
    CrashBeforeBasesAreStored,
}

/// What a round the harness stepped did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoundDone {
    /// How many items each remote change the engine sent held, in order.
    pub remote_changes: Vec<usize>,
    /// How many records the server saved or deleted.
    pub records_pushed: usize,
    /// Whether the device crashed where it was asked to.
    pub crashed: bool,
}

impl RoundDone {
    /// Whether the round changed anything on the device or the server.
    #[must_use]
    pub const fn changed_anything(&self) -> bool {
        !self.remote_changes.is_empty() || self.records_pushed > 0
    }
}

/// Who takes the engine's messages: the app, woken as by a thread, or storage itself, before any app is launched.
pub enum AppSide<'a> {
    /// The app on its host, which this passes the engine's wake to.
    Woken(&'a mut dyn FnMut()),
    /// No app: each remote change is written through this storage, as the app would.
    Storage(&'a Storage),
}

impl std::fmt::Debug for AppSide<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Woken(_) => f.write_str("AppSide::Woken"),
            Self::Storage(_) => f.write_str("AppSide::Storage"),
        }
    }
}

/// One device's sync engine, stepped by the harness on the caller's thread.
#[derive(Debug)]
pub struct DeviceEngine {
    rounds: SyncRounds,
    queues: Arc<Mutex<Queues>>,
    part_work: PartWorkSender,
    next_request: u64,
}

impl DeviceEngine {
    /// An engine with `access` that reaches the library file through `part_work`, and the app's end of it.
    #[must_use]
    pub fn new(access: SyncAccess, part_work: PartWorkSender, seed: u8) -> (Self, SyncEngine) {
        let mut nonce_number: u64 = 0;
        let rounds = SyncRounds::new(access, move || {
            nonce_number += 1;
            let mut nonce = [seed; 12];
            nonce[..8].copy_from_slice(&nonce_number.to_le_bytes());
            nonce
        });
        let queues = Arc::new(Mutex::new(Queues::default()));
        let link = HarnessLink(Arc::clone(&queues));
        (
            Self {
                rounds,
                queues,
                part_work,
                next_request: 1,
            },
            SyncEngine::over(link),
        )
    }

    /// Runs a round on `server`, as a device does when the server says another device changed something, until
    /// `end`.
    ///
    /// # Errors
    ///
    /// Says why when the engine waits for an app that sends nothing, or storage fails.
    pub fn run_round(
        &mut self,
        server: &mut MemoryServer,
        app: &mut AppSide<'_>,
        end: RoundEnd,
    ) -> Result<RoundDone, String> {
        self.rounds.want_round();
        let mut done = RoundDone::default();
        loop {
            let messages: Vec<ToEngine> = lock(&self.queues).to_engine.drain(..).collect();
            for message in messages {
                self.rounds.take_message(message);
            }
            match self.rounds.next_step() {
                RoundStep::Pull(request) => {
                    let answer = server.pull(signed(&self.rounds), &request);
                    self.rounds.take_pull_answer(answer);
                }
                RoundStep::Push(request) => {
                    let answer = server.push(signed(&self.rounds), &request);
                    self.rounds.take_push_answer(answer);
                }
                RoundStep::RunPartWork(work) => {
                    if end == RoundEnd::CrashBeforeBasesAreStored && stores_bases(&work) {
                        done.crashed = true;
                        return Ok(done);
                    }
                    if let SyncPartWork::RecordsPushed(pushed) = &work {
                        done.records_pushed += pushed
                            .iter()
                            .filter(|record| {
                                matches!(
                                    record,
                                    PushedRecord::Saved { .. }
                                        | PushedRecord::Settled { forget: true, .. }
                                )
                            })
                            .count();
                    }
                    let answer = self.run_part_work(work)?;
                    self.rounds.take_part_work_answer(answer);
                }
                RoundStep::Tell(message) => {
                    if let ToApp::RemoteChange { remote_change, .. } = &message {
                        done.remote_changes.push(remote_change.items.len());
                    }
                    self.tell_app(message, app)?;
                }
                RoundStep::Wait => {
                    if lock(&self.queues).to_engine.is_empty() {
                        return Err("the engine waits for the app, which sent nothing".to_owned());
                    }
                }
                RoundStep::Rest => return Ok(done),
            }
        }
    }

    fn run_part_work(
        &self,
        work: SyncPartWork,
    ) -> Result<Result<notebook_sync::PartWorkAnswer, notebook_store::StoreError>, String> {
        let (answer, answered) = mpsc::channel();
        self.part_work
            .send(Box::new(SyncPartWorkJob::new(work, move |result| {
                let _taken_or_ended = answer.send(result);
            })))
            .map_err(|ended| ended.to_string())?;
        answered
            .recv()
            .map_err(|_ended| "the storage thread ended".to_owned())
    }

    fn tell_app(&mut self, message: ToApp, app: &mut AppSide<'_>) -> Result<(), String> {
        match app {
            AppSide::Woken(pass_wakes) => {
                let wake = {
                    let mut queues = lock(&self.queues);
                    queues.to_app.push_back(message);
                    queues.wake.clone()
                };
                if let Some(wake) = wake {
                    wake.wake();
                }
                pass_wakes();
            }
            AppSide::Storage(storage) => {
                let ToApp::RemoteChange {
                    change,
                    remote_change,
                } = message
                else {
                    return Ok(());
                };
                let ids: Vec<_> = remote_change.items.iter().map(|item| item.id).collect();
                let number = RequestNumber(self.next_request);
                self.next_request += 1;
                storage
                    .send(
                        number,
                        StorageRequest::ApplyRemoteChange(Box::new(remote_change)),
                    )
                    .map_err(|ended| ended.to_string())?;
                let reply = storage.wait_for_reply().ok_or("the storage thread ended")?;
                let refused = match reply.answer {
                    Ok(StorageAnswer::RemoteChangeWritten(written)) => written.refused,
                    _ => ids,
                };
                lock(&self.queues)
                    .to_engine
                    .push_back(ToEngine::ChangeApplied { change, refused });
            }
        }
        Ok(())
    }
}

const fn signed(rounds: &SyncRounds) -> SignedIn {
    rounds.access().signed
}

fn stores_bases(work: &SyncPartWork) -> bool {
    matches!(work, SyncPartWork::RecordsPushed(pushed)
        if pushed.iter().any(|record| matches!(record, PushedRecord::Saved { .. })))
}

/// Brings the library file at `library_file` in step with the server before any app opens it.
///
/// It leaves the file as a device that joined the library and synced once would: it pushes what the file holds and
/// pulls what the server holds.
///
/// # Errors
///
/// Says why when storage or a round fails.
pub fn sync_library_file(
    library_file: &Path,
    access: SyncAccess,
    server: &mut MemoryServer,
    seed: u8,
) -> Result<(), String> {
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    storage
        .send(
            RequestNumber(0),
            StorageRequest::Open(library_file.to_path_buf()),
        )
        .map_err(|ended| ended.to_string())?;
    match storage.wait_for_reply().map(|reply| reply.answer) {
        Some(Ok(StorageAnswer::Opened)) => {}
        other => return Err(format!("the library file does not open: {other:?}")),
    }
    let (mut engine, _end) = DeviceEngine::new(access, part_work, seed);
    engine.rounds.take_message(ToEngine::Foreground);
    engine.run_round(server, &mut AppSide::Storage(&storage), RoundEnd::AtRest)?;
    storage
        .send(RequestNumber(u64::MAX), StorageRequest::Close)
        .map_err(|ended| ended.to_string())?;
    storage.wait_for_reply().ok_or("the storage thread ended")?;
    Ok(())
}
