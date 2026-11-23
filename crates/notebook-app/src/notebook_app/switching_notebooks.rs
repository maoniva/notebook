use host_contract::{HostRequest, ScrollerMove};
use notebook_model::NotebookId;
use notebook_store::LaunchRequest;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn read_other_notebook(&mut self, notebook: NotebookId) {
        let Some(state) = self.host_state else {
            return;
        };
        self.save(self.last_event_time);
        let environment = self.text_layout_environment(state, self.model.text_size());
        let blocks_per_screen = self.blocks_per_screen();
        let request = LaunchRequest {
            notebook: Some(notebook),
            note_order: Some(self.library.note_order()),
            environment: self.storage_environment(environment),
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen,
            now: self.wall_time(self.last_event_time),
        };
        if !self.library.open_other_notebook(request) {
            return;
        }
        self.launch_environment = Some(environment);
        self.view = None;
        self.layouts.clear();
        self.far_read_place = None;
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.follow_note_read(
                (
                    None,
                    &notebook_notes_sidebar::NoteListRows::Notes(&[], self.model.note_order()),
                ),
                self.last_event_time,
            );
        }
        self.library.keep_current_notebook(notebook);
    }

    pub(super) fn follow_switched_notebook(&mut self) {
        let open = self.model.open_sidebars();
        if let Some(strip) = self.sidebars.strip.as_mut() {
            strip.jump_open(
                interface_kit::OpenSidebars {
                    left: open.notes,
                    right: open.info,
                },
                self.last_event_time,
            );
        }
        self.bring_view_up_to_date();
        self.search_again();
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
