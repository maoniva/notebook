use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostTime, KeyEvent, PointerEvent, RequestId,
    ScrollEvent, ServiceResult, TextCommand,
};
use interface_kit::is_host_scroller_move;
use notebook_editor::{Action, NamedAction};

use super::NotebookShell;
use super::menu_bar::chosen_menu_bar_action;

/// Whether `event` is news about the app, and not input, which the app's other events take, among the events
/// [`is_taken_by_the_app`] names.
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
/// ([`is_app_event`]), a move of a host's scroller no view's scroller took, which the notebook view's
/// scroller follows, with the new note pull, a choice of a menu bar item the app knows, which the app ignores where the
/// key of the item's action is ignored, and any service reply no leaf took, as one whose request the notebook view's
/// leaf drained before it was gone.
pub fn is_taken_by_the_app(event: &HostEvent) -> bool {
    is_app_event(event)
        || is_host_scroller_move(event)
        || matches!(event.kind, HostEventKind::ServiceReply { .. })
        || chosen_menu_bar_action(&event.kind).is_some()
}

#[derive(Clone, Copy)]
enum PlatformEdit {
    EditMenuWanted { after_tap_in_place: bool },
    SelectionDrag { started: bool },
    CaretFloat { started: bool },
    TextInputEnded,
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
            HostEventKind::TextInputEnded => Self::TextInputEnded,
            HostEventKind::PlatformPasteControlPressed => Self::PasteControlPressed,
            _ => return None,
        })
    }
}

impl NotebookShell {
    /// Follows each of the pointer's events that no open menu or dialog takes, with the new note control's and the chrome's
    /// fading, the keyboard's focus and what the sidebars do for it: the kit sends the news before any view takes the event, and the shell
    /// applies it after the views and the leaf have taken it. A finger's press on a sidebar, except on the
    /// toolbar, hides the toolbar, one on the toolbar's bar closes its more menu, a mouse's enter or move over the toolbar, the
    /// new note control or a sidebar pane of the strip with no mouse button held shapes the pointer and shows the toolbar, and a mouse's cancel with no mouse button held, or its primary
    /// button's release, ends a selection still going; after a release the held leaf took, the selection is already
    /// ended and that does nothing. The mouse's primary press or release, or its cancel, lets the toolbar show on a
    /// move again after a remote change ended a drag.
    pub fn follow_any_pointer(&mut self, pointer: &PointerEvent, time: HostTime) {
        self.last_event_time = time;
        let button_held_before = self.mouse_buttons_held.any_button();
        self.mouse_buttons_held.follow_pointer(pointer);
        self.end_selection_for_mouse_cancel_with_no_button_held(pointer, button_held_before);
        self.end_selection_for_mouse_primary_release(pointer, time);
        self.close_more_menu_for_a_press_on_the_bar(pointer);
        self.follow_mouse_over_new_note_control_place(pointer, time);
        self.follow_pointer_over_the_sidebars(pointer, time);
        self.follow_pointer_with_chrome(pointer, time);
        self.focus_follows_pointer(pointer);
    }

    pub(crate) fn take_notebook_view_scroll(
        &mut self,
        scroll: ScrollEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| {
            shell.offer_scroll_to_notebook_view_then_sidebars(scroll, time);
            EventOutcome::Handled
        })
    }

    pub(crate) fn take_notebook_view_pointer(
        &mut self,
        pointer: PointerEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| {
            if shell.press_beside_spelling_bar_closes_it(&pointer) {
                return EventOutcome::Handled;
            }
            shell.handle_notebook_view_pointer(pointer, time)
        })
    }

    pub(crate) fn take_notebook_view_key(
        &mut self,
        key: &KeyEvent,
        time: HostTime,
    ) -> EventOutcome {
        self.take_notebook_view_input(time, |shell| match shell.offer_key_to_spelling_bar(key) {
            EventOutcome::Handled => EventOutcome::Handled,
            EventOutcome::Ignored => shell.handle_key(key, time),
        })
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
            PlatformEdit::TextInputEnded => self.apply_action(Action::EndSelection, time),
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
