use host_contract::{EventOutcome, HostEvent, HostEventKind};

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
    /// The dialog's part of `event`, input offered to the dialog first of every screen, since it takes every input
    /// while it shows.
    pub(super) fn dialog_screen_takes(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        self.last_event_time = event.time;
        self.sidebars.dialog_time = self.sidebars.dialog_time.max(event.time);
        self.dialog_takes_event(event)
    }

    /// The open menu's part of `event`.
    pub(super) fn menu_screen_takes(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        self.open_menu_takes_event(event)
    }

    /// The keyboard focus's part of `event`, which takes nothing: a press moves the focus.
    pub(super) fn keyboard_focus_screen_follows(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind {
            self.focus_follows_pointer(pointer, event.time);
        }
    }

    /// The toolbar's part of `event`: a press or a scroll on it, or a move of its scroller. The chrome follows the
    /// pointer first.
    pub(super) fn toolbar_screen_takes(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if let HostEventKind::Pointer(pointer) = &event.kind {
            self.follow_pointer_with_chrome(pointer, event.time);
            return self.toolbar_takes_pointer(pointer, event.time);
        }
        self.toolbar_takes_scroll(event)
            .then_some(EventOutcome::Handled)
    }

    /// The sidebars' part of `event`: the search field's input, the strip's pan, a press on a sidebar, and the note
    /// list's keys, scrolls and scroller.
    pub(super) fn sidebars_screen_takes(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if let Some(outcome) = self.search_field_takes_event(event) {
            return Some(outcome);
        }
        match &event.kind {
            HostEventKind::Pointer(pointer) => self
                .strip_takes_pointer(pointer, event.time)
                .or_else(|| self.sidebars_take_pointer(pointer, event.time)),
            HostEventKind::Scroll(_) => self
                .note_list_takes_event(event)
                .map(|_| EventOutcome::Handled),
            _ => self.note_list_takes_event(event),
        }
    }

    /// The notebook view's part of `event`, the last screen offered input: what the screens over it left, with the
    /// app's own keys, the clipboard's replies and the menu bar's choices. It settles every input.
    pub(super) fn notebook_view_screen_takes(&mut self, event: &HostEvent) -> EventOutcome {
        let time = event.time;
        match &event.kind {
            HostEventKind::Pointer(pointer) => self.handle_pointer_beside_the_screens(*pointer, time),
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
            HostEventKind::ServiceReply { id, result } => {
                self.take_service_reply(*id, result.clone(), time)
            }
            other => self.take_menu_bar_choice(other, time),
        }
    }
}
