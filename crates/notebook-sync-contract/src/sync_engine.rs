use std::error::Error;
use std::fmt;
use std::sync::Arc;

use crate::messages::{ToApp, ToEngine};

/// The engine has ended, so it takes no more messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncEngineEnded;

impl fmt::Display for SyncEngineEnded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the sync engine has ended")
    }
}

impl Error for SyncEngineEnded {}

/// A function the engine calls, from its own thread, each time a message for the app is ready.
#[derive(Clone)]
pub struct EngineWake(Arc<dyn Fn() + Send + Sync>);

impl EngineWake {
    /// A wake that calls `wake`.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    /// Calls the function.
    pub fn wake(&self) {
        (self.0)();
    }
}

impl fmt::Debug for EngineWake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EngineWake")
    }
}

/// What carries messages between the app and an engine, behind [`SyncEngine`]: an engine's thread, a test's harness
/// that steps an engine with no thread, or a test's scripted link.
pub trait SyncEngineLink: fmt::Debug + Send {
    /// Sends a message to the engine, without waiting.
    ///
    /// # Errors
    ///
    /// Returns an error when the engine has ended.
    fn send(&self, message: ToEngine) -> Result<(), SyncEngineEnded>;

    /// The next message for the app, if one is ready. Never waits.
    fn try_receive(&self) -> Option<ToApp>;

    /// Calls `wake` each time a message for the app is ready from now on, and once at once, in case one became ready
    /// before.
    fn wake_on_message(&self, wake: EngineWake);
}

/// The app's end of the link to the engine. Sending never waits, and messages are taken when the interface thread
/// is woken.
#[derive(Debug)]
pub struct SyncEngine {
    link: Box<dyn SyncEngineLink>,
}

impl SyncEngine {
    /// The app's end of `link`.
    pub fn over(link: impl SyncEngineLink + 'static) -> Self {
        Self {
            link: Box::new(link),
        }
    }

    /// Sends a message to the engine, without waiting.
    ///
    /// # Errors
    ///
    /// Returns an error when the engine has ended.
    pub fn send(&self, message: ToEngine) -> Result<(), SyncEngineEnded> {
        self.link.send(message)
    }

    /// The next message for the app, if one is ready. Never waits.
    #[must_use]
    pub fn try_receive(&self) -> Option<ToApp> {
        self.link.try_receive()
    }

    /// Calls `wake`, from the engine's thread, each time a message for the app is ready.
    pub fn wake_on_message(&self, wake: EngineWake) {
        self.link.wake_on_message(wake);
    }
}
