use host_contract::HostRequest;
use notebook_editor::{Action, NamedAction};

use crate::shell::NotebookShell;

impl NotebookShell {
    /// Closes the toolbar's more menu and asks the host to show the platform's edit menu, as a press of the menu's item
    /// does.
    pub fn ask_for_edit_menu(&mut self) {
        self.close_more_menu();
        self.apply_action(
            Action::Named(NamedAction::ShowEditMenu),
            self.last_event_time,
        );
        self.remember_selection_head_note();
    }

    pub(in crate::shell) fn close_more_menu(&mut self) {
        if let Some(toolbar) = self.toolbar.toolbar.as_mut()
            && toolbar.close_menu()
        {
            self.requests.push(HostRequest::Frame);
        }
    }
}
