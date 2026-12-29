use host_contract::{HostRequest, ScrollerMove};
use notebook_model::NotebookId;
use notebook_store::{LaunchPlace, LaunchRequest};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn read_other_notebook(&mut self, notebook: NotebookId) {
        let Some(state) = self.host_state.clone() else {
            return;
        };
        self.save(self.last_event_time);
        let settings_before = self.settings_in_effect().cloned();
        self.hold_settings_in_effect(self.settings_in_effect_in(Some(notebook)));
        let environment = self.text_layout_environment(&state);
        let blocks_per_screen = self.blocks_per_screen();
        let request = LaunchRequest {
            opens_at: LaunchPlace::WhereItWas,
            notebook: Some(notebook),
            note_order: Some(self.library.note_order()),
            environment: self.storage_environment(environment),
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen,
            now: self.wall_time(self.last_event_time),
        };
        if !self.library.open_other_notebook(request) {
            self.hold_settings_in_effect(settings_before);
            return;
        }
        self.note_text_column_laid_out(&state);
        self.launch_environment = Some(environment);
        self.drop_notebook_view();
        self.notebook_view_scrolling.forget_note_gone_to();
        self.forget_spelling();
        self.far_read_place = None;
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.follow_note_read(None, notebook_notes_sidebar::NoteListRows::Notes(&[]));
        }
        self.library.keep_current_notebook(notebook);
    }

    pub(super) fn follow_switched_notebook(&mut self) {
        let open = self.model.open_sidebars();
        self.jump_strip_to_open_sidebars(interface_kit::OpenSidebars {
            left: open.notes,
            right: open.info,
        });
        self.bring_view_up_to_date();
        self.scroller_move = Some(ScrollerMove::Jump);
        self.report_own_change(true);
        self.keep_note_list_in_place(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn note_current_notebook(&mut self) {
        if self.model.current_notebook().is_none()
            && let Some(notebook) = self.library.notebook()
        {
            self.model = self.model.clone().with_current_notebook(notebook.id);
        }
    }
}
