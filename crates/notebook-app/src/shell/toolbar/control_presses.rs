use host_contract::{HostRequest, PointerEvent, PointerPhase};

use crate::shell::NotebookShell;

impl NotebookShell {
    /// Follows a press of the toolbar's control named `control`, such as by running its action.
    pub fn press_toolbar_control(&mut self, control: &str) {
        let Some(toolbar) = self.toolbar.toolbar.as_mut() else {
            return;
        };
        let action = toolbar.press(control);
        self.requests.push(HostRequest::Frame);
        if let Some(action) = action {
            self.run_action(action, self.last_event_time);
        }
        self.remember_selection_head_note();
    }

    pub(in crate::shell) fn close_more_menu_for_a_press_on_the_bar(
        &mut self,
        pointer: &PointerEvent,
    ) {
        let on_the_bar = self.toolbar.toolbar.as_ref().is_some_and(|toolbar| {
            self.toolbar.placed && toolbar.rect().contains(pointer.position)
        });
        if pointer.phase == PointerPhase::Down && on_the_bar {
            self.close_more_menu();
        }
    }
}
