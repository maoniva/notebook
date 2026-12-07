use host_contract::{
    EventOutcome, HitKind, HostRequest, HostTime, Key, KeyEvent, NamedKey, PointerEvent,
    PointerPhase,
};
use interface_kit::{ControlId, FocusCause, opens_menu, presses_button};
use notebook_editor::{Action, NamedAction, Sidebar};
use notebook_notes_sidebar::{NEW_NOTE_BUTTON, NOTE_ORDER_BUTTON, NOTEBOOK_SWITCHER, SEARCH_FIELD};

use super::NotebookShell;

/// The notebook view's id, the control the keyboard's focus starts on and returns to.
pub const NOTEBOOK_VIEW: ControlId = ControlId::new("notebook view", 0);
/// The root view's id, the main control of the kit's keyboard focus, which the kit's focus is on while the shell's is
/// on the notebook view, so that the notebook view is described focused only while the window is too.
pub const NOTEBOOK_ROOT: ControlId = ControlId::new("notebook", 0);
const NOTES_SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
const NEW_NOTE: ControlId = ControlId::new("new note", 0);

impl NotebookShell {
    pub(super) fn focus_takes_key(
        &mut self,
        key: &KeyEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if !self.keyboard_focus.may_move_on(key) || self.search_field_keeps(key) {
            return None;
        }
        let controls = self.views_described.clone();
        let before = self.keyboard_focus.focused();
        self.keyboard_focus.keep_among(&controls);
        if self.keyboard_focus.handle_key(key, &controls) {
            self.follow_keyboard_focus(before, time);
            return Some(EventOutcome::Handled);
        }
        self.follow_keyboard_focus(before, time);
        self.focused_control_takes_key(key, time)
    }

    fn focused_control_takes_key(
        &mut self,
        key: &KeyEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        let focused = self.keyboard_focus.focused();
        if focused == NOTEBOOK_SWITCHER && opens_menu(key) {
            self.keyboard_focus.key_used();
            self.open_switcher_menu(true);
            return Some(EventOutcome::Handled);
        }
        if focused == NOTE_ORDER_BUTTON && opens_menu(key) {
            self.keyboard_focus.key_used();
            self.open_note_order_menu(true);
            return Some(EventOutcome::Handled);
        }
        let actions_of = self
            .sidebars
            .info
            .as_ref()
            .and_then(|info| info.note_of_actions_button(focused));
        if let Some(note) = actions_of.filter(|_| opens_menu(key)) {
            self.keyboard_focus.key_used();
            self.open_note_actions_menu(note, true);
            return Some(EventOutcome::Handled);
        }
        let pressed = presses_button(key);
        let action = match focused {
            NOTES_SIDEBAR_BUTTON if pressed => NamedAction::ToggleSidebar(Sidebar::Notes),
            NEW_NOTE | NEW_NOTE_BUTTON if pressed => NamedAction::NewNote,
            _ => return None,
        };
        self.keyboard_focus.key_used();
        Some(self.run_action(action, time))
    }

    pub(super) const fn key_names_action_here(&self, action: NamedAction) -> bool {
        self.model.notebook_view_focused() || action.applies_wherever_the_focus_is()
    }

    pub(super) fn focus_follows_pointer(&mut self, pointer: &PointerEvent, time: HostTime) {
        if pointer.phase != PointerPhase::Down {
            return;
        }
        let on_notebook_text = self.kind_of_hit(pointer.position) == HitKind::Text;
        let before = self.keyboard_focus.focused();
        let showed = self.keyboard_focus.shows();
        self.keyboard_focus.pointer_pressed();
        if on_notebook_text {
            self.keyboard_focus
                .move_to(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
        if showed {
            self.requests.push(HostRequest::Frame);
        }
        self.follow_keyboard_focus(before, time);
    }

    pub(super) fn focus_notebook_view(&mut self, time: HostTime) {
        let before = self.keyboard_focus.focused();
        self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::App);
        self.follow_keyboard_focus(before, time);
    }

    pub(super) fn follow_keyboard_focus(&mut self, before: ControlId, time: HostTime) {
        let focused = self.keyboard_focus.focused();
        if focused == before {
            return;
        }
        self.requests.push(HostRequest::Frame);
        let on_notebook_view = focused == NOTEBOOK_VIEW;
        if on_notebook_view != (before == NOTEBOOK_VIEW) {
            self.apply_action(Action::FocusNotebookView(on_notebook_view), time);
            if on_notebook_view {
                self.start_text_input();
            } else if focused == SEARCH_FIELD {
                self.end_composition_and_hand_text_input_to_a_kit_field();
            } else {
                self.end_composition_and_stop_text_input();
            }
        }
    }

    pub(super) fn focus_given_to_views(&self) -> ControlId {
        let focused = self.keyboard_focus.focused();
        if focused == NOTEBOOK_VIEW {
            NOTEBOOK_ROOT
        } else {
            focused
        }
    }

    pub(super) fn follow_focus_of_views(&mut self, focused: ControlId) {
        let before = self.keyboard_focus.focused();
        self.keyboard_focus.move_to(focused, FocusCause::Pointer);
        self.follow_keyboard_focus(before, self.last_event_time);
    }

    fn search_field_keeps(&self, key: &KeyEvent) -> bool {
        self.search_field_has_focus() && key.key != Key::Named(NamedKey::Tab)
    }
}
