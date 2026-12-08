use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostTime, PointerEvent, RequestId, ServiceResult,
};

use super::NotebookShell;

/// Whether `event` is news about the app, which the app takes itself ([`NotebookShell::take_app_event`]), and not
/// input for the screens, which the kit offers to them the topmost first.
pub const fn is_app_event(event: &HostEvent) -> bool {
    matches!(
        event.kind,
        HostEventKind::Started(_)
            | HostEventKind::StateChanged(_)
            | HostEventKind::Lifecycle(_)
            | HostEventKind::WindowFocus(_)
            | HostEventKind::Wake
            | HostEventKind::WokenByThread
            | HostEventKind::WindowPlaced(_)
    )
}

impl NotebookShell {
    /// Follows each of the pointer's events that no open menu or dialog takes, with the chrome's fading and the
    /// keyboard's focus, after the wrapped screen and the views have taken it.
    pub fn follow_any_pointer(&mut self, pointer: &PointerEvent, time: HostTime) {
        self.last_event_time = time;
        self.follow_pointer_with_chrome(pointer, time);
        self.focus_follows_pointer(pointer);
    }

    pub(super) fn notebook_view_screen_takes(&mut self, event: &HostEvent) -> EventOutcome {
        if self.toolbar_takes_scroll(event) {
            return EventOutcome::Handled;
        }
        let time = event.time;
        match &event.kind {
            HostEventKind::Pointer(pointer) => {
                self.handle_pointer_beside_the_screens(*pointer, time)
            }
            HostEventKind::Scroll(scroll) => {
                self.scroll_beside_the_screens(*scroll, time);
                EventOutcome::Handled
            }
            _ => self
                .notebook_view_scroller_takes(event)
                .unwrap_or_else(|| self.take_notebook_view_input(event)),
        }
    }

    fn take_notebook_view_input(&mut self, event: &HostEvent) -> EventOutcome {
        let time = event.time;
        match &event.kind {
            HostEventKind::Key(key) => self.handle_key(key, time),
            HostEventKind::TextCommand(command) => self.handle_text_command(*command, time),
            _ => EventOutcome::Ignored,
        }
    }

    /// Takes one of the platform's editing events, which the kit offers the notebook view's leaf while it holds the
    /// text input.
    pub(crate) fn take_platform_edit(&mut self, event: &HostEvent) -> EventOutcome {
        self.last_event_time = event.time;
        let time = event.time;
        let outcome = match &event.kind {
            HostEventKind::EditMenuWanted { after_tap_in_place } => {
                self.take_edit_menu_wanted(*after_tap_in_place, time)
            }
            HostEventKind::PlatformSelectionDragStarted => {
                self.take_platform_selection_drag(true, time)
            }
            HostEventKind::PlatformSelectionDragEnded => {
                self.take_platform_selection_drag(false, time)
            }
            HostEventKind::KeyboardCaretFloatStarted => self.take_keyboard_caret_float(true, time),
            HostEventKind::KeyboardCaretFloatEnded => self.take_keyboard_caret_float(false, time),
            HostEventKind::PlatformPasteControlPressed => {
                self.run_action(notebook_editor::NamedAction::Paste, time)
            }
            _ => EventOutcome::Ignored,
        };
        if outcome == EventOutcome::Handled {
            self.remember_selection_head_note();
        }
        outcome
    }

    /// Takes the reply to a service the notebook view's leaf drained the request for.
    pub(crate) fn take_drained_service_reply(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
        time: HostTime,
    ) -> EventOutcome {
        self.last_event_time = time;
        let outcome = self.take_service_reply(id, result.clone(), time);
        self.remember_selection_head_note();
        outcome
    }
}
