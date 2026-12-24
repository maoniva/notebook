use host_contract::{HostEvent, HostEventKind};

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn a_dialog_keeps_the_settings_pane_as_it_is(&self, event: &HostEvent) -> bool {
        self.shell()
            .event_toggles_the_settings_pane_where_a_dialog_may_ask(event)
            && self.kit.a_modal_overlay_is_open()
    }

    pub(super) fn in_the_mode_in_effect(&self, mut event: HostEvent) -> HostEvent {
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &mut event.kind
        {
            self.shell.borrow_mut().draw_in_mode_in_effect(state);
        }
        event
    }
}
