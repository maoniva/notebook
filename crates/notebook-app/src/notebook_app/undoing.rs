use host_contract::{EventOutcome, HostTime};
use notebook_library::OpenLibrary;
use notebook_model::Time;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn undo(&mut self, time: HostTime) -> EventOutcome {
        if self.library.read_to_undo() {
            self.take_in_read_note();
            while self.library.read_on_to_undo() {
                self.wait_for_storage();
            }
        }
        let patch = self.library.patch_to_undo();
        self.apply_undo_patch(patch, OpenLibrary::undo, time)
    }

    pub(super) fn redo(&mut self, time: HostTime) -> EventOutcome {
        if self.library.read_to_redo() {
            self.take_in_read_note();
            while self.library.read_on_to_redo() {
                self.wait_for_storage();
            }
        }
        let patch = self.library.patch_to_redo();
        self.apply_undo_patch(patch, OpenLibrary::redo, time)
    }

    pub(super) fn take_in_read_note(&mut self) {
        self.far_read_top_in_note = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
        self.bring_view_up_to_date();
    }

    fn apply_undo_patch(
        &mut self,
        patch: Option<notebook_editing::Patch>,
        apply: fn(&mut OpenLibrary, Time),
        time: HostTime,
    ) -> EventOutcome {
        let Some(patch) = patch else {
            return EventOutcome::Ignored;
        };
        self.apply_with_layout(&patch, apply);
        self.show_selection_moved(time, true);
        EventOutcome::Handled
    }
}
