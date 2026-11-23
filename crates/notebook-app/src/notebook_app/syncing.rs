use host_contract::{HostRequest, HostTime, Lifecycle, Secrets, ThreadWaker};
use notebook_store::{RemoteChange, ReplyWake};
use notebook_sync_contract::{
    EngineWake, KeyStoreAnswer, RemoteChangeNumber, SyncEngine, SyncStatus, ToApp, ToEngine,
};

use super::NotebookApp;
use super::editing::ChangeToLayOut;

/// The engine the app syncs through, if any, and the newest sync status it sent.
#[derive(Debug, Default)]
pub struct AppSync {
    engine: Option<SyncEngine>,
    status: Option<SyncStatus>,
}

impl NotebookApp {
    /// The app, syncing through `engine`: it tells the engine of its lifecycle and of each save, takes in each remote
    /// change the engine sends as another device's change to the library, and keeps the newest sync status.
    #[must_use]
    pub fn with_sync_engine(mut self, engine: SyncEngine) -> Self {
        self.sync.engine = Some(engine);
        self
    }

    /// The newest sync status the engine sent, or `None` when the app syncs nothing or was told none yet.
    ///
    /// The notes sidebar does not show it yet, so this is how a test sees it.
    #[must_use]
    pub const fn sync_status(&self) -> Option<SyncStatus> {
        self.sync.status
    }

    pub(super) fn follow_lifecycle(&mut self, lifecycle: Lifecycle, time: HostTime) {
        match lifecycle {
            Lifecycle::Foreground => {
                self.come_to_foreground();
                self.tell_engine_foreground();
            }
            Lifecycle::Background => {
                self.save_on_leaving(time);
                self.tell_engine(ToEngine::Background);
            }
            Lifecycle::CloseRequested => self.save_and_close(time),
        }
    }

    /// Tells the engine the app is in front, or closes it when the host keeps no secrets, since no engine can join a
    /// library there.
    pub(super) fn tell_engine_foreground(&mut self) {
        let keeps_no_secrets = self
            .host_state
            .is_some_and(|state| state.abilities.secrets == Secrets::Unavailable);
        if keeps_no_secrets {
            self.tell_engine(ToEngine::Close);
            self.sync.engine = None;
        } else {
            self.tell_engine(ToEngine::Foreground);
        }
    }

    pub(super) fn tell_engine(&mut self, message: ToEngine) {
        if let Some(engine) = self.sync.engine.as_ref()
            && engine.send(message).is_err()
        {
            self.sync.engine = None;
        }
    }

    pub(super) fn wake_on_replies_and_engine_messages(&self, waker: ThreadWaker) {
        if let Some(engine) = self.sync.engine.as_ref() {
            let engine_waker = waker.clone();
            engine.wake_on_message(EngineWake::new(move || engine_waker.wake()));
        }
        self.library
            .wake_on_reply(ReplyWake::new(move || waker.wake()));
    }

    pub(super) fn take_in_what_the_engine_sent(&mut self) {
        while let Some(message) = self.sync.engine.as_ref().and_then(SyncEngine::try_receive) {
            match message {
                ToApp::Status(status) => self.sync.status = Some(status),
                ToApp::RemoteChange {
                    change,
                    remote_change,
                } => self.take_in_remote_change(change, remote_change),
                ToApp::AskKeyStore(_) => {
                    self.tell_engine(ToEngine::KeyStoreAnswered(KeyStoreAnswer::Unavailable));
                }
            }
        }
    }

    fn take_in_remote_change(&mut self, change: RemoteChangeNumber, remote_change: RemoteChange) {
        let time = self.last_event_time;
        let view = self.view_to_save();
        let taken = self
            .library
            .write_remote_change(remote_change, view, self.wall_time(time));
        let laid_out = ChangeToLayOut {
            put: &taken.put,
            remove: &taken.remove,
            put_notes: &taken.put_notes,
            remove_notes: &taken.remove_notes,
            changed_notes: &taken.changed_notes,
        };
        self.lay_out_change(&laid_out, |library, _| library.apply_remote(&taken));
        self.bring_view_up_to_date();
        self.requests.push(HostRequest::Frame);
        self.tell_engine(ToEngine::ChangeApplied {
            change,
            refused: taken.refused,
        });
    }
}
