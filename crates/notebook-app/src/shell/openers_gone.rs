use geometry::Point;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    NoteListAsk, NoteRowPress, NotesSidebarDialog, NotesSidebarDialogOpener, NotesSidebarMenuOpener,
};

use super::NotebookShell;
use super::note_list::note_list_rows;

impl NotebookShell {
    /// Forgets a menu, calendar or dialog of the sidebars once the control it opened from has gone, as its views drop
    /// it then.
    pub fn forget_overlays_of_openers_gone(&mut self) {
        let opener_shows = self
            .sidebars
            .notes_sidebar_menu
            .as_ref()
            .is_none_or(|menu| match menu.opener {
                NotesSidebarMenuOpener::NotebookSwitcher => {
                    self.notebook_switcher_look().is_shown()
                }
                NotesSidebarMenuOpener::NoteOrder => self.notes_sidebar_look().note_order.is_some(),
            });
        if !opener_shows || !self.notes_sidebar_shows() {
            self.sidebars.notes_sidebar_menu = None;
        }
        let dialog_opener_shows = (self.sidebars.notes_sidebar_dialog.as_ref())
            .is_none_or(|dialog| self.notes_sidebar_dialog_opener_shows(dialog.opener));
        if !dialog_opener_shows {
            self.sidebars.notes_sidebar_dialog = None;
        }
        if !self.notes_sidebar_shows() {
            self.sidebars.note_row_menu = None;
        }
        self.forget_note_row_menu_of_row_gone();
        self.forget_note_actions_of_header_gone();
    }

    fn notes_sidebar_dialog_opener_shows(&self, opener: NotesSidebarDialogOpener) -> bool {
        self.notes_sidebar_shows()
            && match opener {
                NotesSidebarDialogOpener::NotebookSwitcher => {
                    self.notebook_switcher_look().is_shown()
                }
                NotesSidebarDialogOpener::NoteOrder => {
                    self.notes_sidebar_look().note_order.is_some()
                }
                NotesSidebarDialogOpener::Row(key) => (self.sidebars.notes_sidebar_dialog.as_ref())
                    .and_then(NotesSidebarDialog::deletes_note)
                    .is_some_and(|note| self.row_shows_note(key, note)),
            }
    }

    fn forget_note_row_menu_of_row_gone(&mut self) {
        let row_stays = (self.sidebars.note_row_menu.as_ref())
            .is_none_or(|menu| self.row_shows_note(menu.row, menu.note));
        if !row_stays {
            self.sidebars.note_row_menu = None;
        }
    }

    fn row_shows_note(&self, row: u64, note: NoteId) -> bool {
        let press = NoteRowPress::Menu {
            row,
            at: Point::new(0.0, 0.0),
        };
        let search_found = self.search_found();
        let rows = note_list_rows(
            &self.library,
            self.model.note_list_shows(),
            search_found.as_ref(),
        );
        self.sidebars.note_list.as_ref().is_some_and(|note_list| {
            matches!(
                note_list.answer(press, rows).ask,
                Some(NoteListAsk::Menu { note: row_note, .. }) if row_note == note
            )
        })
    }
}

impl NotebookShell {
    pub(super) fn notes_sidebar_menu_open(&self, opener: NotesSidebarMenuOpener) -> bool {
        self.sidebars
            .notes_sidebar_menu
            .as_ref()
            .is_some_and(|menu| menu.opener == opener)
    }
}
