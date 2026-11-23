use host_contract::{
    EventOutcome, HitKind, HostRequest, HostTime, Key, KeyEvent, KeyState, NamedKey, PointerEvent,
    PointerPhase, TextInputRequest,
};
use interface_kit::{ControlId, DescribesControls, FocusCause};
use notebook_editor::{Action, NamedAction, Sidebar};
use notebook_notes_sidebar::{NOTEBOOK_SWITCHER, opens_menu};

use super::NotebookApp;

/// The notebook view's id, the control the keyboard's focus starts on and returns to.
pub const NOTEBOOK_VIEW: ControlId = ControlId::new("notebook view", 0);
const NOTE_LIST: ControlId = ControlId::new("note list", 0);
const NOTES_SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
const NEW_NOTE: ControlId = ControlId::new("new note", 0);
const NOTES_SIDEBAR_NEW_NOTE: ControlId = ControlId::new("notes sidebar new note", 0);
const NOTE_ORDER_BUTTON: ControlId = ControlId::new("notes sidebar note order", 0);

impl NotebookApp {
    pub(super) fn focus_takes_key(
        &mut self,
        key: &KeyEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if !self.keyboard_focus.may_move_on(key) {
            return None;
        }
        let controls = self.control_descriptions();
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
            self.open_switcher_menu(true, time);
            return Some(EventOutcome::Handled);
        }
        if focused == NOTE_ORDER_BUTTON && opens_menu(key) {
            self.keyboard_focus.key_used();
            self.open_note_order_menu(true, time);
            return Some(EventOutcome::Handled);
        }
        let actions_of = self
            .sidebars
            .info
            .as_ref()
            .and_then(|info| info.note_of_actions_button(focused));
        if let Some(note) = actions_of.filter(|_| opens_menu(key)) {
            self.keyboard_focus.key_used();
            self.open_note_actions_menu_by_key(note, time);
            return Some(EventOutcome::Handled);
        }
        let pressed = key.state == KeyState::Pressed
            && !key.repeat
            && match &key.key {
                Key::Named(NamedKey::Enter) => true,
                Key::Character(text) => text == " ",
                Key::Named(_) => false,
            };
        let action = match focused {
            NOTES_SIDEBAR_BUTTON if pressed => NamedAction::ToggleSidebar(Sidebar::Notes),
            NEW_NOTE | NOTES_SIDEBAR_NEW_NOTE if pressed => NamedAction::NewNote,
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
        let on_notebook_text = self.kind_of_hit(pointer.position) == HitKind::Text
            && !self.search_field_contains(pointer.position);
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

    pub(super) fn follow_keyboard_focus(&mut self, before: ControlId, time: HostTime) {
        let focused = self.keyboard_focus.focused();
        if let Some(note_list) = self.sidebars.note_list.as_mut()
            && note_list.set_focused(focused == NOTE_LIST)
        {
            self.requests.push(HostRequest::Frame);
        }
        if focused == before {
            return;
        }
        self.requests.push(HostRequest::Frame);
        let on_notebook_view = focused == NOTEBOOK_VIEW;
        if on_notebook_view != (before == NOTEBOOK_VIEW) {
            self.apply_action(Action::FocusNotebookView(on_notebook_view), time);
            if on_notebook_view {
                self.start_text_input();
            } else if self.text_input_started {
                self.end_composition_for_own_change();
                self.text_input_started = false;
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Stop));
            }
        }
        self.follow_search_field_focus(before);
    }
}
