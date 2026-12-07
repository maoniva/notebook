use host_contract::KeyEvent;
use interface_kit::{ControlDescription, ControlId, Role, opens_menu, presses_button};
use notebook_editor::{NamedAction, Sidebar};
use notebook_notes_sidebar::NotesSidebarButton;

use super::NotebookShell;

/// The button that shows or hides the notes sidebar.
pub const NOTES_SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
/// The new note control at the end of the notebook view.
pub const NEW_NOTE_CONTROL: ControlId = ControlId::new("new note", 0);

/// A control that a key used while it had the keyboard's focus, which the view that describes it sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlUsedByKey {
    /// A button of the notes sidebar: New Note, the note order button or the notebook switcher.
    NotesSidebar(NotesSidebarButton),
    /// The button that shows or hides the notes sidebar.
    NotesSidebarButton,
    /// The new note control.
    NewNoteControl,
    /// The Note Actions button of a note's header in the info sidebar, by the id it is described with.
    NoteActions(ControlId),
}

/// The control of the sidebars that `key` uses: Return or Space on the button that shows the notes sidebar.
#[must_use]
pub fn sidebars_control_used(
    described: &ControlDescription,
    key: &KeyEvent,
) -> Option<ControlUsedByKey> {
    (described.id == NOTES_SIDEBAR_BUTTON && presses_button(key))
        .then_some(ControlUsedByKey::NotesSidebarButton)
}

/// The new note control, when `key` is Return or Space on it.
#[must_use]
pub fn new_note_control_used(
    described: &ControlDescription,
    key: &KeyEvent,
) -> Option<ControlUsedByKey> {
    (described.id == NEW_NOTE_CONTROL && presses_button(key))
        .then_some(ControlUsedByKey::NewNoteControl)
}

/// The Note Actions button of the info sidebar that `key` opens the menu of: Return, Space, Down or Up on it.
#[must_use]
pub fn info_sidebar_control_used(
    described: &ControlDescription,
    key: &KeyEvent,
) -> Option<ControlUsedByKey> {
    (described.role == Role::MenuButton && opens_menu(key))
        .then_some(ControlUsedByKey::NoteActions(described.id))
}

impl NotebookShell {
    /// Does what a key does to `control`: opens a menu, makes a new note or shows or hides the notes sidebar, and draws
    /// the keyboard's focus.
    pub fn use_control_by_key(&mut self, control: ControlUsedByKey) {
        self.keyboard_focus.key_used();
        let time = self.last_event_time;
        match control {
            ControlUsedByKey::NotesSidebar(NotesSidebarButton::NotebookSwitcher) => {
                self.open_switcher_menu(true);
            }
            ControlUsedByKey::NotesSidebar(NotesSidebarButton::NoteOrder) => {
                self.open_note_order_menu(true);
            }
            ControlUsedByKey::NotesSidebar(NotesSidebarButton::NewNote)
            | ControlUsedByKey::NewNoteControl => {
                let _ = self.run_action(NamedAction::NewNote, time);
            }
            ControlUsedByKey::NotesSidebarButton => {
                let _ = self.run_action(NamedAction::ToggleSidebar(Sidebar::Notes), time);
            }
            ControlUsedByKey::NoteActions(button) => {
                let note = (self.sidebars.info.as_ref())
                    .and_then(|info| info.note_of_actions_button(button));
                if let Some(note) = note {
                    self.open_note_actions_menu(note, true);
                }
            }
        }
    }
}
