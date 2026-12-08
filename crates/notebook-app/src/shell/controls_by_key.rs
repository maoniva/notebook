use host_contract::KeyEvent;
use interface_kit::{ControlDescription, presses_button};
use notebook_editor::{NamedAction, Sidebar};
use notebook_model::NoteId;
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
    /// The Note Actions button of a note's header in the info sidebar, by the header's note.
    NoteActions(NoteId),
}

/// The control of the shell's described views that `key` uses: Return or Space on the button that shows the notes
/// sidebar or on the new note control.
#[must_use]
pub fn control_used_by_key(
    described: &ControlDescription,
    key: &KeyEvent,
) -> Option<ControlUsedByKey> {
    let id = described.id;
    if id == SHOW_NOTES_SIDEBAR_BUTTON && presses_button(key) {
        return Some(ControlUsedByKey::ShowNotesSidebarButton);
    }
    (id == NEW_NOTE_CONTROL && presses_button(key)).then_some(ControlUsedByKey::NewNoteControl)
}

impl NotebookShell {
    /// Does what a key does to `control`: opens a menu, makes a new note or shows or hides the notes sidebar. A Note
    /// Actions button whose note is gone does nothing, and the key, which the kit already took, goes no further.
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
            ControlUsedByKey::NoteActions(note) => {
                self.open_note_actions_menu(note, true);
            }
        }
    }
}
