use host_contract::{EventOutcome, HostRequest, HostTime, Key, KeyEvent, KeyState, NamedKey, TextInputRequest};
use interface_kit::{ControlId, DescribesControls, FocusCause};
use notebook_editor::{Action, NamedAction, Sidebar};
use notebook_notes_sidebar::{NOTEBOOK_SWITCHER, opens_menu};

use super::NotebookApp;

/// The notebook view's id, the control the keyboard's focus starts on and returns to.
pub const NOTEBOOK_VIEW: ControlId = ControlId::new("notebook view", 0);
const NOTE_LIST: ControlId = ControlId::new("note list", 0);
const NOTES_SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
const NEW_NOTE: ControlId = ControlId::new("new note", 0);

impl NotebookApp {
    /// Offers `key` to the keyboard's focus and then to the control that has it, and says what came of it, or `None`
    /// when neither took it, so that it goes on to the app's actions.
    pub(super) fn focus_takes_key(&mut self, key: &KeyEvent, time: HostTime) -> Option<EventOutcome> {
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

    fn focused_control_takes_key(&mut self, key: &KeyEvent, time: HostTime) -> Option<EventOutcome> {
        let focused = self.keyboard_focus.focused();
        if focused == NOTEBOOK_SWITCHER && opens_menu(key) {
            self.keyboard_focus.key_used();
            self.open_notebook_menu(true, time);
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
            NEW_NOTE if pressed => NamedAction::NewNote,
            _ => return None,
        };
        self.keyboard_focus.key_used();
        Some(self.run_action(action, time))
    }

    /// Whether a key naming `action` applies now: any while the notebook view has the keyboard's focus, and
    /// otherwise only those that act wherever the focus is.
    pub(super) const fn key_names_action_here(&self, action: NamedAction) -> bool {
        self.model.notebook_view_focused() || action.applies_wherever_the_focus_is()
    }

    /// A press of the pointer: the focus is no longer drawn, and a press on the notebook view's text gives it back to
    /// the notebook view.
    pub(super) fn focus_follows_press(&mut self, on_notebook_text: bool, time: HostTime) {
        let before = self.keyboard_focus.focused();
        let showed = self.keyboard_focus.shows();
        self.keyboard_focus.pointer_pressed();
        if on_notebook_text {
            self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
        if showed {
            self.requests.push(HostRequest::Frame);
        }
        self.follow_keyboard_focus(before, time);
    }

    fn follow_keyboard_focus(&mut self, before: ControlId, time: HostTime) {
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
    }
}
