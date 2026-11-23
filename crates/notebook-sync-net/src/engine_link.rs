use std::collections::VecDeque;
use std::fmt;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use notebook_sync_contract::{EngineWake, SyncEngineEnded, SyncEngineLink, ToApp, ToEngine};
use sync_protocol::{ServerFailure, ServerFrame};

use crate::server_socket::SocketStopper;

/// What reaches the sync thread: a message from the app, or news from a socket thread.
#[derive(Debug)]
pub enum Arrival {
    /// A message of the sync contract from the app.
    FromApp(ToEngine),
    /// News from the socket thread of the socket with this number.
    Socket(u64, SocketNews),
}

/// What a socket thread tells the sync thread.
#[derive(Debug)]
pub enum SocketNews {
    /// The socket opened, and this closes it.
    Opened(Option<SocketStopper>),
    /// The socket could not open.
    NotOpened(ServerFailure),
    /// The server sent a frame.
    Frame(ServerFrame),
    /// The socket closed, with the server's code if one came.
    Closed(Option<u16>),
}

/// The messages for the app, and the function that wakes the interface thread when one is ready.
#[derive(Debug, Default)]
pub struct AppOutbox {
    messages: Mutex<VecDeque<ToApp>>,
    wake: Mutex<Option<EngineWake>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppOutbox {
    /// Puts `message` behind the others and wakes the interface thread.
    pub fn put(&self, message: ToApp) {
        lock(&self.messages).push_back(message);
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake.wake();
        }
    }
}

/// The app's end of the sync thread: messages go to the thread's channel, and come back through an outbox.
pub struct ThreadLink {
    arrivals: Sender<Arrival>,
    outbox: Arc<AppOutbox>,
}

impl ThreadLink {
    /// The end that sends to `arrivals` and takes from `outbox`.
    pub const fn new(arrivals: Sender<Arrival>, outbox: Arc<AppOutbox>) -> Self {
        Self { arrivals, outbox }
    }
}

impl fmt::Debug for ThreadLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ThreadLink")
    }
}

impl SyncEngineLink for ThreadLink {
    fn send(&self, message: ToEngine) -> Result<(), SyncEngineEnded> {
        self.arrivals
            .send(Arrival::FromApp(message))
            .map_err(|_ended| SyncEngineEnded)
    }

    fn try_receive(&self) -> Option<ToApp> {
        lock(&self.outbox.messages).pop_front()
    }

    fn wake_on_message(&self, wake: EngineWake) {
        *lock(&self.outbox.wake) = Some(wake.clone());
        wake.wake();
    }
}

impl Drop for ThreadLink {
    fn drop(&mut self) {
        let _ended_already = self.arrivals.send(Arrival::FromApp(ToEngine::Close));
    }
}
