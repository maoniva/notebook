use host_contract::KeyEvent;
use interface_kit::{ControlDescription, ControlId, opens_menu, presses_button};
use notebook_editor::{NamedAction, Sidebar};
use notebook_info_sidebar::is_note_actions_button;
use notebook_notes_sidebar::NotesSidebarButton;

use super::NotebookShell;
use super::new_note_control::NEW_NOTE_CONTROL;
use super::sidebars::SHOW_NOTES_SIDEBAR_BUTTON;

/// A control that a key used while it had the keyboard's focus, which the view that describes it sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlUsedByKey {
    /// A button in the notes sidebar: New Note, the note order button or the notebook switcher.
    ButtonOfNotesSidebar(NotesSidebarButton),
    /// The button that shows or hides the notes sidebar.
    ShowNotesSidebarButton,
    /// The new note control.
    NewNoteControl,
    /// The Note Actions button of a note's header in the info sidebar, by the id it is described with.
    NoteActions(ControlId),
}

/// The control of the shell's described views that `key` uses: Return or Space on the button that shows the notes
/// sidebar or on the new note control, and Return, Space, Down or Up on a Note Actions button.
#[must_use]
pub fn control_used_by_key(
    described: &ControlDescription,
    key: &KeyEvent,
) -> Option<ControlUsedByKey> {
    let id = described.id;
    if id == SHOW_NOTES_SIDEBAR_BUTTON && presses_button(key) {
        return Some(ControlUsedByKey::ShowNotesSidebarButton);
    }
    if id == NEW_NOTE_CONTROL && presses_button(key) {
        return Some(ControlUsedByKey::NewNoteControl);
    }
    (is_note_actions_button(id) && opens_menu(key)).then_some(ControlUsedByKey::NoteActions(id))
}

impl NotebookShell {
    /// Does what a key does to `control`: opens a menu, makes a new note or shows or hides the notes sidebar, and draws
    /// the keyboard's focus, which the shell draws until the kit's focus is the only one (#526). A Note Actions id whose
    /// note is gone does nothing, and the key, which the kit already took, goes no further.
    pub fn use_control_by_key(&mut self, control: ControlUsedByKey) {
        let time = self.last_event_time;
        match control {
            ControlUsedByKey::ButtonOfNotesSidebar(NotesSidebarButton::NotebookSwitcher) => {
                self.open_switcher_menu(true);
            }
            ControlUsedByKey::ButtonOfNotesSidebar(NotesSidebarButton::NoteOrder) => {
                self.open_note_order_menu(true);
            }
            ControlUsedByKey::ButtonOfNotesSidebar(NotesSidebarButton::NewNote) => {
                self.press_new_note_in_header();
            }
            ControlUsedByKey::NewNoteControl => {
                let _ = self.run_action(NamedAction::NewNote, time);
            }
            ControlUsedByKey::ShowNotesSidebarButton => {
                let _ = self.run_action(NamedAction::ToggleSidebar(Sidebar::Notes), time);
            }
            ControlUsedByKey::NoteActions(button) => {
                let note = (self.sidebars.info.as_ref())
                    .and_then(|info| info.note_of_actions_button(button));
                let Some(note) = note else {
                    return;
                };
                self.open_note_actions_menu(note, true);
            }
        }
        self.keyboard_focus.key_used();
    }
}
