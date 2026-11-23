use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Instant;

use notebook_store::{PartWorkSender, StoreError};
use notebook_sync::{
    PartWorkAnswer, RoundStep, SyncAccess, SyncPartWork, SyncPartWorkJob, SyncRounds,
};
use notebook_sync_contract::{SyncEngine, ToEngine};
use ring::rand::{SecureRandom, SystemRandom};
use sync_protocol::{ServerAnswer, ServerFailure, ServerFrame, SignedIn, SocketEvent, SyncServer};

use crate::backoff::Backoff;
use crate::engine_link::{AppOutbox, Arrival, SocketNews, ThreadLink};
use crate::network_server::NetworkServer;
use crate::server_address::SyncServerAddress;
use crate::server_socket::{PING_INTERVAL, SocketStopper};

/// Starts the sync thread and returns the app's end of it.
///
/// The thread syncs the library open on the storage thread with the server at `address` as a device with `access`,
/// reaching the library file through `part_work`.
///
/// The thread starts nothing before the app's first [`ToEngine::Foreground`]. It runs a round then, at each
/// `Foreground` and `Saved`, when the socket says another device changed something or opens again, and after a
/// failure once its [`Backoff`] has passed while the app is in front. While the app is in front it keeps the socket
/// open, through a socket thread of its own, and opens it again after it closes, with a backoff of its own. At
/// [`ToEngine::Background`] it closes the socket and waits for no backoff, but finishes the round under way and runs
/// one for each later save. It ends at [`ToEngine::Close`], or when the app's end is dropped.
///
/// # Errors
///
/// Returns an error when the operating system cannot start a thread.
///
/// # Panics
///
/// The sync thread panics when the operating system gives no random bytes for a nonce, rather than seal a payload
/// under one that may repeat.
pub fn start_sync_thread(
    address: SyncServerAddress,
    access: SyncAccess,
    part_work: PartWorkSender,
) -> std::io::Result<SyncEngine> {
    let (arrivals_sender, arrivals) = mpsc::channel();
    let outbox = Arc::new(AppOutbox::default());
    let random = SystemRandom::new();
    let rounds = SyncRounds::new(access, move || {
        let mut nonce = [0; 12];
        random
            .fill(&mut nonce)
            .expect("the operating system gives random bytes");
        nonce
    });
    let mut sync_thread = SyncThread {
        rounds,
        server: NetworkServer::new(address),
        part_work,
        outbox: Arc::clone(&outbox),
        arrivals,
        arrivals_sender: arrivals_sender.clone(),
        in_front: false,
        closed: false,
        round_under_way: false,
        round_failure: None,
        round_backoff: Backoff::default(),
        round_retry_at: None,
        socket: SocketState::Shut,
        socket_number: 0,
        socket_backoff: Backoff::default(),
        socket_retry_at: None,
    };
    thread::Builder::new()
        .name("sync".to_owned())
        .spawn(move || sync_thread.run())?;
    Ok(SyncEngine::over(ThreadLink::new(arrivals_sender, outbox)))
}

#[derive(Debug)]
enum SocketState {
    Shut,
    Opening,
    Open(Option<SocketStopper>),
}

struct SyncThread {
    rounds: SyncRounds,
    server: NetworkServer,
    part_work: PartWorkSender,
    outbox: Arc<AppOutbox>,
    arrivals: Receiver<Arrival>,
    arrivals_sender: Sender<Arrival>,
    in_front: bool,
    closed: bool,
    round_under_way: bool,
    round_failure: Option<ServerFailure>,
    round_backoff: Backoff,
    round_retry_at: Option<Instant>,
    socket: SocketState,
    socket_number: u64,
    socket_backoff: Backoff,
    socket_retry_at: Option<Instant>,
}

impl SyncThread {
    fn run(&mut self) {
        while !self.closed {
            self.run_steps();
            let deadline = [self.round_retry_at, self.socket_retry_at]
                .into_iter()
                .flatten()
                .min();
            let arrival = match deadline {
                Some(deadline) => self
                    .arrivals
                    .recv_timeout(deadline.saturating_duration_since(Instant::now())),
                None => self
                    .arrivals
                    .recv()
                    .map_err(|_ended| RecvTimeoutError::Disconnected),
            };
            match arrival {
                Ok(Arrival::FromApp(message)) => self.take_message(message),
                Ok(Arrival::Socket(number, news)) => self.take_socket_news(number, news),
                Err(RecvTimeoutError::Timeout) => self.deadline_passed(),
                Err(RecvTimeoutError::Disconnected) => self.take_message(ToEngine::Close),
            }
        }
        self.shut_socket();
    }

    const fn signed(&self) -> SignedIn {
        self.rounds.access().signed
    }

    fn run_steps(&mut self) {
        loop {
            match self.rounds.next_step() {
                RoundStep::Pull(request) => {
                    let answer = self.server.pull(self.signed(), &request);
                    self.note_answer(&answer);
                    self.rounds.take_pull_answer(answer);
                }
                RoundStep::Push(request) => {
                    let answer = self.server.push(self.signed(), &request);
                    self.note_answer(&answer);
                    self.rounds.take_push_answer(answer);
                }
                RoundStep::RunPartWork(work) => {
                    self.round_under_way = true;
                    let answer = self.run_part_work(work);
                    self.rounds.take_part_work_answer(answer);
                }
                RoundStep::Tell(message) => self.outbox.put(message),
                RoundStep::Wait => return,
                RoundStep::Rest => {
                    self.round_rested();
                    return;
                }
            }
        }
    }

    fn note_answer<T>(&mut self, answer: &ServerAnswer<T>) {
        self.round_under_way = true;
        match answer {
            Ok(_) => self.round_backoff.start_again(),
            Err(failure) => self.round_failure = Some(failure.clone()),
        }
    }

    fn round_rested(&mut self) {
        if !std::mem::take(&mut self.round_under_way) {
            return;
        }
        if let Some(failure) = self.round_failure.take()
            && self.in_front
        {
            self.round_retry_at = Some(Instant::now() + self.round_backoff.wait_after(&failure));
        }
    }

    fn run_part_work(&self, work: SyncPartWork) -> Result<PartWorkAnswer, StoreError> {
        let (answer, answered) = mpsc::channel();
        let job = SyncPartWorkJob::new(work, move |result| {
            let _taken_or_ended = answer.send(result);
        });
        if self.part_work.send(Box::new(job)).is_err() {
            return Err(StoreError::NotOpen);
        }
        answered.recv().unwrap_or(Err(StoreError::NotOpen))
    }

    fn take_message(&mut self, message: ToEngine) {
        match &message {
            ToEngine::Foreground => {
                self.in_front = true;
                self.round_retry_at = None;
                self.round_backoff.start_again();
                self.socket_backoff.start_again();
                self.socket_retry_at = None;
                self.open_socket();
            }
            ToEngine::Background => {
                self.in_front = false;
                self.round_retry_at = None;
                self.socket_retry_at = None;
                self.shut_socket();
            }
            ToEngine::Close => {
                self.closed = true;
                self.shut_socket();
            }
            ToEngine::Saved | ToEngine::ChangeApplied { .. } | ToEngine::KeyStoreAnswered(_) => {}
        }
        self.rounds.take_message(message);
    }

    fn deadline_passed(&mut self) {
        let now = Instant::now();
        if self.round_retry_at.is_some_and(|retry_at| retry_at <= now) {
            self.round_retry_at = None;
            self.rounds.want_round();
        }
        if self.socket_retry_at.is_some_and(|retry_at| retry_at <= now) {
            self.socket_retry_at = None;
            self.open_socket();
        }
    }

    fn open_socket(&mut self) {
        if !self.in_front || self.closed || !matches!(self.socket, SocketState::Shut) {
            return;
        }
        self.socket_number += 1;
        let number = self.socket_number;
        let address = self.server.address().clone();
        let signed = self.signed();
        let arrivals = self.arrivals_sender.clone();
        let started = thread::Builder::new()
            .name("sync socket".to_owned())
            .spawn(move || run_socket(address, signed, number, &arrivals));
        if started.is_ok() {
            self.socket = SocketState::Opening;
        } else {
            self.socket_closed(None);
        }
    }

    fn shut_socket(&mut self) {
        if let SocketState::Open(Some(stopper)) = &self.socket {
            stopper.stop();
        }
        self.socket = SocketState::Shut;
        self.socket_number += 1;
    }

    fn socket_closed(&mut self, failure: Option<&ServerFailure>) {
        self.socket = SocketState::Shut;
        if self.in_front && !self.closed {
            let failure = failure.cloned().unwrap_or(ServerFailure::NoReply);
            self.socket_retry_at = Some(Instant::now() + self.socket_backoff.wait_after(&failure));
        }
    }

    fn take_socket_news(&mut self, number: u64, news: SocketNews) {
        if number != self.socket_number {
            if let SocketNews::Opened(Some(stopper)) = news {
                stopper.stop();
            }
            return;
        }
        match news {
            SocketNews::Opened(stopper) => self.socket = SocketState::Open(stopper),
            SocketNews::NotOpened(failure) => self.socket_closed(Some(&failure)),
            SocketNews::Frame(ServerFrame::Ready { .. }) => {
                self.socket_backoff.start_again();
                self.rounds.want_round();
            }
            SocketNews::Frame(ServerFrame::ChangesAvailable { .. }) => self.rounds.want_round(),
            SocketNews::Frame(ServerFrame::LibraryDeleted | ServerFrame::Unauthorized) => {}
            SocketNews::Closed(_code) => self.socket_closed(None),
        }
    }
}

fn run_socket(
    address: SyncServerAddress,
    signed: SignedIn,
    number: u64,
    arrivals: &Sender<Arrival>,
) {
    let mut server = NetworkServer::new(address);
    let socket = match server.open_socket(signed) {
        Ok(socket) => socket,
        Err(failure) => {
            let _ended = arrivals.send(Arrival::Socket(number, SocketNews::NotOpened(failure)));
            return;
        }
    };
    let opened = SocketNews::Opened(server.socket_stopper(socket));
    if arrivals.send(Arrival::Socket(number, opened)).is_err() {
        return;
    }
    loop {
        for event in server.socket_events(socket, PING_INTERVAL) {
            let news = match event {
                SocketEvent::Frame(frame) => SocketNews::Frame(frame),
                SocketEvent::Closed { code } => {
                    let _ended = arrivals.send(Arrival::Socket(number, SocketNews::Closed(code)));
                    return;
                }
            };
            if arrivals.send(Arrival::Socket(number, news)).is_err() {
                return;
            }
        }
    }
}
