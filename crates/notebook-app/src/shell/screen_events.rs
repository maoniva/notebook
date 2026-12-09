use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostTime, KeyEvent, PointerButton, PointerEvent,
    PointerKind, PointerPhase, RequestId, ScrollEvent, ServiceResult, TextCommand,
};
use notebook_editor::NamedAction;

use super::NotebookShell;
use super::menu_bar::chosen_menu_bar_action;

/// Whether `event` is news about the app, and not input for the screens, which the kit offers to them the topmost
/// first; the app takes it itself, among the events [`is_taken_by_the_app`] names.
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

/// Whether the app's other events take `event` for the app ([`NotebookShell::take_app_event`]): news about the app
/// ([`is_app_event`]), a choice of a menu bar item the app knows, which acts whatever has the focus, and any service
/// reply no leaf or wrapped control took, as one whose request the notebook view's leaf drained before it was gone.
pub fn is_taken_by_the_app(event: &HostEvent) -> bool {
    is_app_event(event)
        || matches!(event.kind, HostEventKind::ServiceReply { .. })
        || chosen_menu_bar_action(&event.kind).is_some()
}

fn is_mouse_event_the_notebook_view_screen_takes(pointer: &PointerEvent) -> bool {
    pointer.kind == PointerKind::Mouse
        && match pointer.phase {
            PointerPhase::Up => true,
            PointerPhase::Down => !matches!(
                pointer.button,
                Some(PointerButton::Primary | PointerButton::Secondary)
            ),
            PointerPhase::Enter
            | PointerPhase::Move
            | PointerPhase::Leave
            | PointerPhase::Cancel => false,
        }
}

#[derive(Clone, Copy)]
enum PlatformEdit {
    EditMenuWanted { after_tap_in_place: bool },
    SelectionDrag { started: bool },
    CaretFloat { started: bool },
    PasteControlPressed,
}

impl PlatformEdit {
    const fn of(kind: &HostEventKind) -> Option<Self> {
        Some(match kind {
            HostEventKind::EditMenuWanted { after_tap_in_place } => Self::EditMenuWanted {
                after_tap_in_place: *after_tap_in_place,
            },
            HostEventKind::PlatformSelectionDragStarted => Self::SelectionDrag { started: true },
            HostEventKind::PlatformSelectionDragEnded => Self::SelectionDrag { started: false },
            HostEventKind::KeyboardCaretFloatStarted => Self::CaretFloat { started: true },
            HostEventKind::KeyboardCaretFloatEnded => Self::CaretFloat { started: false },
            HostEventKind::PlatformPasteControlPressed => Self::PasteControlPressed,
            _ => return None,
        })
    }
}

impl NotebookShell {
    /// Follows each of the pointer's events that no open menu or dialog takes, with the chrome's fading, the keyboard's
    /// focus and what the sidebars do for it: the kit sends the news before any view takes the event, and the shell
    /// applies it after the wrapped screen, the views and the leaf have taken it. A finger's press on a sidebar, except
    /// on the toolbar, hides the toolbar, a mouse's enter or move over a sidebar pane of the strip with no mouse button
    /// held shapes the pointer and shows the toolbar, and a mouse's cancel with no mouse button held ends a selection
    /// still going.
    pub fn follow_any_pointer(&mut self, pointer: &PointerEvent, time: HostTime) {
        self.last_event_time = time;
        let button_held_before = self.record_mouse_button_held(pointer);
        self.end_selection_for_mouse_cancel_with_no_button_held(pointer, button_held_before);
        self.follow_pointer_over_the_sidebars(pointer, time);
        self.follow_pointer_with_chrome(pointer, time);
        self.focus_follows_pointer(pointer);
    }

    pub(super) fn notebook_view_screen_takes(&mut self, event: &HostEvent) -> EventOutcome {
        if matches!(event.kind, HostEventKind::Scroll(_)) {
            return EventOutcome::Ignored;
        }
        if self.toolbar_row_scroll_view_takes(event) {
            return EventOutcome::Handled;
        }
        match &event.kind {
            HostEventKind::Pointer(pointer)
                if is_mouse_event_the_notebook_view_screen_takes(pointer) =>
            {
                self.handle_pointer_beside_the_screens(*pointer, event.time)
            }
            HostEventKind::Pointer(_) => EventOutcome::Ignored,
            _ => self
                .notebook_view_scroller_takes(event)
                .unwrap_or(EventOutcome::Ignored),
        }
    }

    pub(crate) fn take_notebook_view_scroll(
        &mut self,
        scroll: ScrollEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| {
            shell.offer_scroll_to_toolbar_row_then_notebook_view_then_sidebars(scroll, time);
            EventOutcome::Handled
        })
    }

    pub(crate) fn take_notebook_view_pointer(
        &mut self,
        pointer: PointerEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| {
            shell.handle_pointer_beside_the_screens(pointer, time)
        })
    }

    pub(crate) fn take_notebook_view_key(
        &mut self,
        key: &KeyEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| shell.handle_key(key, time))
    }

    pub(crate) fn take_notebook_view_text_command(
        &mut self,
        command: TextCommand,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| shell.handle_text_command(command, time))
    }

    fn take_notebook_view_input(
        &mut self,
        time: HostTime,
        handle: impl FnOnce(&mut Self) -> EventOutcome,
    ) -> EventOutcome {
        self.last_event_time = time;
        let outcome = handle(self);
        if outcome == EventOutcome::Handled {
            self.remember_selection_head_note();
        }
        outcome
    }

    pub(crate) fn take_platform_editing_event(&mut self, event: &HostEvent) -> EventOutcome {
        let Some(edit) = PlatformEdit::of(&event.kind) else {
            return EventOutcome::Ignored;
        };
        let time = event.time;
        self.last_event_time = time;
        let outcome = match edit {
            PlatformEdit::EditMenuWanted { after_tap_in_place } => {
                self.take_edit_menu_wanted(after_tap_in_place, time)
            }
            PlatformEdit::SelectionDrag { started } => {
                self.take_platform_selection_drag(started, time)
            }
            PlatformEdit::CaretFloat { started } => self.take_keyboard_caret_float(started, time),
            PlatformEdit::PasteControlPressed => self.run_action(NamedAction::Paste, time),
        };
        self.remember_selection_head_note();
        outcome
    }

    pub(super) fn take_service_reply_left_by_the_leaves(
        &mut self,
        event: &HostEvent,
    ) -> Option<EventOutcome> {
        let HostEventKind::ServiceReply { id, result } = &event.kind else {
            return None;
        };
        Some(self.take_service_reply(*id, result.clone(), event.time))
    }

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
