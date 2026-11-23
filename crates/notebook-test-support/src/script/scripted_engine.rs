use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use notebook_sync_contract::{
    EngineWake, SyncEngine, SyncEngineEnded, SyncEngineLink, ToApp, ToEngine,
};

/// A sync engine a script plays, with no engine and no server behind it: it sends the app what the script's steps
/// say and takes every message the app sends.
#[derive(Clone, Debug, Default)]
pub struct ScriptedEngine(Arc<Mutex<ToTheApp>>);

#[derive(Debug, Default)]
struct ToTheApp {
    messages: VecDeque<ToApp>,
    wake: Option<EngineWake>,
}

#[derive(Debug)]
struct ScriptedLink(Arc<Mutex<ToTheApp>>);

impl ScriptedEngine {
    /// The app's end, for an app just launched, which hears nothing sent before.
    pub fn app_end(&self) -> SyncEngine {
        *self.lock() = ToTheApp::default();
        SyncEngine::over(ScriptedLink(Arc::clone(&self.0)))
    }

    /// Sends the app `message` and wakes it, as an engine's thread does.
    pub fn send(&self, message: ToApp) {
        let wake = {
            let mut to_the_app = self.lock();
            to_the_app.messages.push_back(message);
            to_the_app.wake.clone()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn lock(&self) -> MutexGuard<'_, ToTheApp> {
        lock(&self.0)
    }
}

impl SyncEngineLink for ScriptedLink {
    fn send(&self, _: ToEngine) -> Result<(), SyncEngineEnded> {
        Ok(())
    }

    fn try_receive(&self) -> Option<ToApp> {
        lock(&self.0).messages.pop_front()
    }

    fn wake_on_message(&self, wake: EngineWake) {
        lock(&self.0).wake = Some(wake.clone());
        wake.wake();
    }
}

fn lock(to_the_app: &Mutex<ToTheApp>) -> MutexGuard<'_, ToTheApp> {
    to_the_app.lock().unwrap_or_else(PoisonError::into_inner)
}
