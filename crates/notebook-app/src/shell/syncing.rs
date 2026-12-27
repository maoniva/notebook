use host_contract::{
    HostRequest, HostTime, Lifecycle, RequestId, Secrets, ServiceResult, ThreadWaker,
};
use notebook_editor::Action;
use notebook_model::{TextOffset, TextPosition, TextSelection};
use notebook_store::{RemoteChange, ReplyWake};
use notebook_sync_contract::{
    EngineWake, KeyStoreRequest, RemoteChangeNumber, SyncEngine, SyncStatus, ToApp, ToEngine,
};

use super::NotebookShell;
use super::editing::ChangeToLayOut;
use super::selection_reading::within_text;
use crate::key_store_services::{KeyStoreServices, key_store_answer};

/// The engine the app syncs through, if any, the newest sync status it sent, the host's names for its key stores,
/// and the key store requests asked of the host and not yet answered, oldest first.
#[derive(Debug, Default)]
pub struct AppSync {
    engine: Option<SyncEngine>,
    status: Option<SyncStatus>,
    key_store_services: KeyStoreServices,
    key_store_requests: Vec<RequestId>,
}

impl NotebookShell {
    /// Syncs through `engine`: the app tells the engine of its lifecycle and of each save, takes in each remote
    /// change the engine sends as another device's change to the library, and keeps the newest sync status.
    pub fn with_sync_engine(&mut self, engine: SyncEngine) {
        self.sync.engine = Some(engine);
    }

    /// Asks the host's key store for the engine under the names `services` gives, in place of
    /// [`KeyStoreServices::of_the_app`].
    pub fn with_key_store_services(&mut self, services: KeyStoreServices) {
        self.sync.key_store_services = services;
    }

    /// The newest sync status the engine told, or `None` when the app syncs nothing or was told no status yet.
    #[must_use]
    pub const fn sync_status(&self) -> Option<SyncStatus> {
        self.sync.status
    }

    pub(super) fn follow_lifecycle(&mut self, lifecycle: Lifecycle, time: HostTime) {
        match lifecycle {
            Lifecycle::Foreground => {
                self.come_back(time);
                self.come_to_foreground();
                self.close_engine_where_no_secrets_are_kept();
                self.tell_engine(ToEngine::Foreground);
            }
            Lifecycle::Background => {
                self.save_on_leaving(time);
                self.tell_engine(ToEngine::Background);
            }
            Lifecycle::CloseRequested => self.save_and_close(time),
        }
    }

    pub(super) fn close_engine_where_no_secrets_are_kept(&mut self) {
        let keeps_no_secrets = self
            .host_state
            .as_ref()
            .is_some_and(|state| state.abilities.secrets == Secrets::Unavailable);
        if keeps_no_secrets {
            self.tell_engine(ToEngine::Close);
            self.sync.engine = None;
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
                ToApp::Status(status) => self.keep_sync_status(status),
                ToApp::RemoteChange {
                    change,
                    remote_change,
                } => self.take_in_remote_change(change, remote_change),
                ToApp::AskKeyStore(request) => self.ask_key_store(request),
            }
        }
    }

    fn ask_key_store(&mut self, request: KeyStoreRequest) {
        let service = self.sync.key_store_services.service_request(request);
        let id = self.ask_for_service(service);
        self.sync.key_store_requests.push(id);
    }

    pub(super) fn take_key_store_reply(&mut self, id: RequestId, result: &ServiceResult) -> bool {
        let Some(place) = self
            .sync
            .key_store_requests
            .iter()
            .position(|asked| *asked == id)
        else {
            return false;
        };
        self.sync.key_store_requests.remove(place);
        self.tell_engine(ToEngine::KeyStoreAnswered(key_store_answer(result.clone())));
        true
    }

    fn keep_sync_status(&mut self, status: SyncStatus) {
        if self.sync.status == Some(status) {
            return;
        }
        self.sync.status = Some(status);
        self.requests.push(HostRequest::Frame);
    }

    fn take_in_remote_change(&mut self, change: RemoteChangeNumber, remote_change: RemoteChange) {
        let time = self.last_event_time;
        let notes_of_note_date_ends = self.notes_of_note_date_ends();
        let view = self.view_to_save();
        let kept = self.block_kept_on_screen();
        let note_shown = kept.and_then(|block| self.note_of_block(block));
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
        let losing_a_line_break = self.blocks_losing_a_line_break(&taken.remove);
        self.lay_out_change(&laid_out, |library, _| library.apply_remote(&taken, kept));
        self.drop_underlines_of_ignored_words();
        self.forget_typed_text_a_remote_change_reached(&losing_a_line_break);
        if taken.writes_settings() {
            self.follow_changed_settings(self.place_to_keep());
        }
        let notes = self.notes();
        let still_held = notes.iter().find(|note| Some(note.id) == note_shown);
        let shown = still_held.or_else(|| notes.first()).map(|note| note.id);
        self.read_where_no_block_is_loaded(shown);
        self.bring_view_up_to_date();
        self.let_go_of_note_dates_pressed_above_moved_blocks();
        let mouse_buttons_held = self.mouse_buttons_held;
        self.move_note_date_ends_to_their_notes_first_blocks(notes_of_note_date_ends, time);
        self.select_word_carried_under_spelling_menu(time);
        self.keep_selection_within_its_blocks(time);
        self.mouse_buttons_held = mouse_buttons_held;
        self.requests.push(HostRequest::Frame);
        self.tell_engine(ToEngine::ChangeApplied {
            change,
            refused: taken.refused,
        });
        self.leave_a_notebook_that_is_gone(time);
    }

    fn keep_selection_within_its_blocks(&mut self, time: HostTime) {
        let Some(selection) = self.model.text_selection() else {
            return;
        };
        let run = self.library.loaded_run();
        let on_screen = self
            .view
            .as_ref()
            .and_then(notebook_view::NotebookView::viewport_anchor)
            .and_then(|anchor| run.block(anchor.block))
            .or_else(|| run.blocks.first())
            .map(|loaded| loaded.block.id());
        let within = |position: TextPosition| {
            let Some(loaded) = run.block(position.block) else {
                return on_screen.map_or(position, |block| TextPosition {
                    block,
                    text_offset: TextOffset::START,
                    ..position
                });
            };
            within_text(position, loaded.block.text())
        };
        let kept = TextSelection {
            anchor: within(selection.anchor),
            head: within(selection.head),
        };
        if kept != selection {
            self.apply_action(Action::SelectFromPlatform(kept), time);
        }
    }

    fn leave_a_notebook_that_is_gone(&mut self, time: HostTime) {
        let notebooks = self.library.notebooks();
        let open = self.library.notebook().map(|notebook| notebook.id);
        if open.is_some_and(|open| notebooks.iter().any(|listed| listed.id == open)) {
            return;
        }
        if let Some(first) = notebooks.first() {
            self.apply_action(Action::SwitchNotebook(first.id), time);
        }
    }
}
