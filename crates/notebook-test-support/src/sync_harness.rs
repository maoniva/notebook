use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use host_test::TestKeyStore;
use notebook_app::{KeyStoreServices, key_store_answer};
use notebook_store::{PartWorkSender, RequestNumber, Storage, StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{
    EngineSources, PushedRecord, RoundStep, SYNC_FILE_PART, SyncPartWork, SyncPartWorkJob,
    SyncRounds,
};
use notebook_sync_contract::{
    EngineWake, SyncEngine, SyncEngineEnded, SyncEngineLink, ToApp, ToEngine,
};
use sync_protocol::{LibraryId, SignedIn, Timestamp};
use sync_test_server::MemoryServer;
use sync_test_server::contract::ContractServer;

use crate::random::SeededNumbers;

mod part_work_times;
mod rounds_done;

pub use part_work_times::{PartWorkTimes, TimedPartWork};
pub use rounds_done::{RoundDone, RoundEnd};

/// The time of the harness's server, and of each device's clock but for the device's own number of milliseconds
/// after it, so that the first device's library is the oldest.
pub const HARNESS_START: u64 = 1_800_000_000_000;

const SERVER_SEED: u64 = 153;
const WAIT_FOR_THE_APP: Duration = Duration::from_micros(100);
const LONGEST_WAIT_FOR_THE_APP: Duration = Duration::from_secs(60);
const MOST_ROUNDS_TO_SETTLE_A_FILE: u32 = 100;

/// The server the devices of a harness sync with: the in-memory server, or another that turns the same knobs, such as
/// the Worker's test build reached through the network client.
pub enum HarnessServer {
    /// The in-memory server.
    Memory(MemoryServer),
    /// Another server, which the harness only syncs with.
    Other(Box<dyn ContractServer>),
}

impl std::fmt::Debug for HarnessServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory(server) => f.debug_tuple("Memory").field(server).finish(),
            Self::Other(_) => f.write_str("Other"),
        }
    }
}

impl Default for HarnessServer {
    fn default() -> Self {
        Self::Memory(MemoryServer::new(
            Timestamp::new(HARNESS_START).expect("the harness's time is a timestamp"),
            SERVER_SEED,
        ))
    }
}

impl HarnessServer {
    /// The server, as the devices sync with it.
    pub fn contract(&mut self) -> &mut dyn ContractServer {
        match self {
            Self::Memory(server) => server,
            Self::Other(server) => server.as_mut(),
        }
    }

    /// The in-memory server, when it is the one.
    pub const fn memory(&mut self) -> Option<&mut MemoryServer> {
        match self {
            Self::Memory(server) => Some(server),
            Self::Other(_) => None,
        }
    }
}

/// A device's clock and random bytes in the harness, so a device makes the same library ids, keys and nonces every run.
///
/// The clock starts at [`HARNESS_START`] and the device's seed in milliseconds, and moves only as a round whose
/// requests take time says; the bytes come from the seed.
#[derive(Debug)]
pub struct HarnessSources {
    now: Arc<AtomicU64>,
    numbers: SeededNumbers,
}

impl HarnessSources {
    /// The sources of the device whose seed is `seed`.
    #[must_use]
    pub fn of_device(seed: u8) -> Self {
        Self {
            now: Arc::new(AtomicU64::new(HARNESS_START + u64::from(seed))),
            numbers: SeededNumbers::new(u64::from(seed) * 7919),
        }
    }
}

impl EngineSources for HarnessSources {
    fn now(&mut self) -> Timestamp {
        Timestamp::new(self.now.load(Ordering::Relaxed)).unwrap_or_default()
    }

    fn fill_random(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(8) {
            let number = self.numbers.next_number().to_le_bytes();
            chunk.copy_from_slice(&number[..chunk.len()]);
        }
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

/// Who takes the engine's messages: the app, woken as by a thread, or storage itself, before any app is launched.
pub enum AppSide<'a> {
    /// The app on its host, which this passes the engine's wake to and whose key store requests it has answered.
    Woken(&'a mut dyn FnMut()),
    /// The app on its host on another thread, which takes the engine's messages when it is woken and answers in its
    /// own time, so the engine waits for its answers.
    OnAnotherThread,
    /// No app: each remote change is written through this storage, and each key store request answered from this
    /// key store, as the app and its host would.
    Storage(&'a Storage, &'a mut TestKeyStore),
}

impl std::fmt::Debug for AppSide<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Woken(_) => f.write_str("AppSide::Woken"),
            Self::OnAnotherThread => f.write_str("AppSide::OnAnotherThread"),
            Self::Storage(..) => f.write_str("AppSide::Storage"),
        }
    }
}

/// One device's sync engine, stepped by the harness on the caller's thread.
#[derive(Debug)]
pub struct DeviceEngine {
    rounds: SyncRounds,
    clock: Arc<AtomicU64>,
    queues: Arc<Mutex<Queues>>,
    part_work: PartWorkSender,
    next_request: u64,
    part_work_times: Option<PartWorkTimes>,
}

impl DeviceEngine {
    /// The engine of the device whose seed is `seed`, which reaches the library file through `part_work`, and the
    /// app's end of it.
    #[must_use]
    pub fn new(part_work: PartWorkSender, seed: u8) -> (Self, SyncEngine) {
        let sources = HarnessSources::of_device(seed);
        let clock = Arc::clone(&sources.now);
        let rounds = SyncRounds::new(sources);
        let queues = Arc::new(Mutex::new(Queues::default()));
        let link = HarnessLink(Arc::clone(&queues));
        (
            Self {
                rounds,
                clock,
                queues,
                part_work,
                next_request: 1,
                part_work_times: None,
            },
            SyncEngine::over(link),
        )
    }

    /// The library the device is signed in to, once it is.
    #[must_use]
    pub fn library(&self) -> Option<LibraryId> {
        self.rounds.signed_in().map(|signed| signed.library)
    }

    /// The library and session the device is signed in with, once it is, as a test pushes to the server beside it.
    #[must_use]
    pub fn signed_in(&self) -> Option<SignedIn> {
        self.rounds.signed_in()
    }

    /// Every notebook, note and block the device's library file holds, read on its storage thread.
    ///
    /// # Errors
    ///
    /// Says why when storage has ended or a row cannot be read.
    pub fn read_library_rows(&self) -> Result<crate::LibraryRows, String> {
        crate::LibraryRows::read(&self.part_work)
    }

    /// Asks for the next round to read the key store again, as at a return to the front.
    pub const fn read_key_store_again(&mut self) {
        self.rounds.read_key_store_again();
    }

    /// Runs a round on `server`, as a device does when the server says another device changed something, until
    /// `end`.
    ///
    /// # Errors
    ///
    /// Says why when the engine waits for an app that sends nothing, or storage fails.
    pub fn run_round(
        &mut self,
        server: &mut dyn ContractServer,
        app: &mut AppSide<'_>,
        end: RoundEnd,
    ) -> Result<RoundDone, String> {
        self.run_round_holding_the_first_push(server, app, end, &mut |_server| Ok(()))
    }

    /// Runs a round as [`Self::run_round`] does, but holds its first push until `before_push` has done its work on
    /// the server, as another device syncing between this one's pull and its push.
    ///
    /// # Errors
    ///
    /// Says why when the engine waits for an app that sends nothing, storage fails, or `before_push` fails.
    pub fn run_round_holding_the_first_push(
        &mut self,
        server: &mut dyn ContractServer,
        app: &mut AppSide<'_>,
        end: RoundEnd,
        before_push: &mut dyn FnMut(&mut dyn ContractServer) -> Result<(), String>,
    ) -> Result<RoundDone, String> {
        self.rounds.want_round();
        let mut done = RoundDone::default();
        loop {
            done.endings.extend(self.rounds.take_round_ending());
            let messages: Vec<ToEngine> = lock(&self.queues).to_engine.drain(..).collect();
            for message in messages {
                self.rounds.take_message(message);
            }
            let step = self.rounds.next_step();
            self.let_requests_take_time(end, &step);
            match step {
                RoundStep::Pull(signed, request) => {
                    done.pulls += 1;
                    let answer = server.pull(signed, &request);
                    self.rounds.take_pull_answer(answer);
                }
                RoundStep::Push(signed, request) => {
                    if done.pushes == 0 {
                        before_push(server)?;
                    }
                    done.pushes += 1;
                    if end == RoundEnd::AtRestLosingThePushReply && !done.push_reply_lost {
                        done.push_reply_lost = true;
                        server.lose_next_reply();
                    }
                    let answer = server.push(signed, &request);
                    self.rounds.take_push_answer(answer);
                }
                RoundStep::Account(request) => {
                    let answer = request.ask(server);
                    self.rounds.take_account_answer(answer);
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
                    match &message {
                        ToApp::RemoteChange { remote_change, .. } => {
                            done.remote_changes.push(remote_change.items.len());
                        }
                        ToApp::Status(status) => done.statuses.push(*status),
                        ToApp::AskKeyStore(_) => {}
                    }
                    self.tell_app(message, app)?;
                }
                RoundStep::Wait => self.wait_for_the_app(app)?,
                RoundStep::Rest => {
                    done.endings.extend(self.rounds.take_round_ending());
                    return Ok(done);
                }
            }
        }
    }

    fn let_requests_take_time(&self, end: RoundEnd, step: &RoundStep) {
        if let (
            RoundEnd::AtRestWithRequestsTaking(milliseconds),
            RoundStep::Pull(..) | RoundStep::Push(..) | RoundStep::Account(_),
        ) = (end, step)
        {
            self.clock.fetch_add(milliseconds, Ordering::Relaxed);
        }
    }

    /// How many of the engine's messages the app has not taken yet.
    #[must_use]
    pub fn messages_for_the_app(&self) -> MessagesForTheApp {
        MessagesForTheApp(Arc::clone(&self.queues))
    }

    /// Starts timing each piece of part work the engine runs, from sending it to its answer, kept in what this
    /// returns.
    #[must_use]
    pub fn time_part_work(&mut self) -> PartWorkTimes {
        let times = PartWorkTimes::default();
        self.part_work_times = Some(times.clone());
        times
    }

    fn wait_for_the_app(&self, app: &AppSide<'_>) -> Result<(), String> {
        let waited_from = Instant::now();
        while lock(&self.queues).to_engine.is_empty() {
            if !matches!(app, AppSide::OnAnotherThread) {
                return Err("the engine waits for the app, which sent nothing".to_owned());
            }
            if waited_from.elapsed() > LONGEST_WAIT_FOR_THE_APP {
                return Err(format!(
                    "the engine waited {} s for the app, which sent nothing",
                    LONGEST_WAIT_FOR_THE_APP.as_secs()
                ));
            }
            thread::sleep(WAIT_FOR_THE_APP);
        }
        Ok(())
    }

    fn run_part_work(
        &self,
        work: SyncPartWork,
    ) -> Result<Result<notebook_sync::PartWorkAnswer, notebook_store::StoreError>, String> {
        let timed = self
            .part_work_times
            .as_ref()
            .map(|times| (times, TimedPartWork::of(&work), Instant::now()));
        let (answer, answered) = mpsc::channel();
        self.part_work
            .send(Box::new(SyncPartWorkJob::new(work, move |result| {
                let _taken_or_ended = answer.send(result);
            })))
            .map_err(|ended| ended.to_string())?;
        let answer = answered
            .recv()
            .map_err(|_ended| "the storage thread ended".to_owned());
        if let Some((times, piece, started)) = timed {
            times.record(piece, started.elapsed());
        }
        answer
    }

    fn tell_app(&mut self, message: ToApp, app: &mut AppSide<'_>) -> Result<(), String> {
        match app {
            AppSide::Woken(pass_wakes) => {
                self.wake_the_app(message);
                pass_wakes();
            }
            AppSide::OnAnotherThread => self.wake_the_app(message),
            AppSide::Storage(storage, key_store) => {
                let (change, remote_change) = match message {
                    ToApp::RemoteChange {
                        change,
                        remote_change,
                    } => (change, remote_change),
                    ToApp::AskKeyStore(request) => {
                        let service = KeyStoreServices::of_tests().service_request(request);
                        let answer = key_store_answer(key_store.answer(service));
                        lock(&self.queues)
                            .to_engine
                            .push_back(ToEngine::KeyStoreAnswered(answer));
                        return Ok(());
                    }
                    ToApp::Status(_) => return Ok(()),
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

impl DeviceEngine {
    fn wake_the_app(&self, message: ToApp) {
        let wake = {
            let mut queues = lock(&self.queues);
            queues.to_app.push_back(message);
            queues.wake.clone()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }
}

/// A count of the engine's messages the app has not taken yet, which another thread can read.
#[derive(Debug, Clone)]
pub struct MessagesForTheApp(Arc<Mutex<Queues>>);

impl MessagesForTheApp {
    /// How many messages wait for the app now.
    #[must_use]
    pub fn waiting(&self) -> usize {
        lock(&self.0).to_app.len()
    }
}

fn stores_bases(work: &SyncPartWork) -> bool {
    matches!(work, SyncPartWork::RecordsPushed(pushed)
        if pushed.iter().any(|record| matches!(record, PushedRecord::Saved { .. })))
}

/// Brings the library file at `library_file` in step with the server before any app opens it, with the key store
/// `key_store`.
///
/// It joins the oldest library whose key the key store holds, or starts one, then pushes what the file holds and pulls
/// what the server holds, in rounds until one changes nothing, as a round makes at most `PUSH_PASSES` pushes.
///
/// # Errors
///
/// Says why when storage or a round fails.
pub fn sync_library_file(
    library_file: &Path,
    key_store: &mut TestKeyStore,
    server: &mut dyn ContractServer,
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
    let (mut engine, _end) = DeviceEngine::new(part_work, seed);
    engine.rounds.take_message(ToEngine::Foreground);
    let mut settled = false;
    for _ in 0..MOST_ROUNDS_TO_SETTLE_A_FILE {
        let done = engine.run_round(
            server,
            &mut AppSide::Storage(&storage, key_store),
            RoundEnd::AtRest,
        )?;
        if !done.changed_anything() {
            settled = true;
            break;
        }
    }
    if !settled {
        return Err(format!(
            "the library file still changed after {MOST_ROUNDS_TO_SETTLE_A_FILE} rounds"
        ));
    }
    storage
        .send(RequestNumber(u64::MAX), StorageRequest::Close)
        .map_err(|ended| ended.to_string())?;
    storage.wait_for_reply().ok_or("the storage thread ended")?;
    Ok(())
}
