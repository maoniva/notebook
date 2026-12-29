use geometry::Point;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    NoteList, NoteListAsk, NoteRowPress, NotebookSwitcher, NotesSidebarDialog,
    NotesSidebarDialogOpener, NotesSidebarHeader, NotesSidebarMenuOpener,
};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;
use super::note_list::note_list_rows;

impl NotebookShell {
    /// Forgets a menu, calendar or dialog of the sidebars once the control it opened from has gone, as its views drop
    /// it then, and a dialog about a notebook once that is no longer the current notebook. Gives the notebook view its
    /// text input back once a dialog went so.
    pub fn forget_outdated_overlays_and_take_typing_back(&mut self) {
        let dialog_showed = self.sidebar_dialog_shows();
        self.forget_outdated_overlays();
        if dialog_showed && !self.sidebar_dialog_shows() && self.focus_is_on(NOTEBOOK_VIEW) {
            self.start_text_input();
        }
    }

    fn forget_outdated_overlays(&mut self) {
        let opener_shows = self
            .sidebars
            .notes_sidebar_menu
            .as_ref()
            .is_none_or(|menu| match menu.opener {
                NotesSidebarMenuOpener::NotebookSwitcher => self.notebook_switcher_shows(),
                NotesSidebarMenuOpener::NoteListFilter => self.note_list_filter_button_shows(),
            });
        if !opener_shows || !self.notes_sidebar_shows() {
            self.sidebars.notes_sidebar_menu = None;
        }
        let dialog_opener_shows = (self.sidebars.notes_sidebar_dialog.as_ref())
            .is_none_or(|dialog| self.notes_sidebar_dialog_opener_shows(dialog.opener));
        if !dialog_opener_shows || !self.notes_sidebar_dialog_applies_to_current_notebook() {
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
                NotesSidebarDialogOpener::NotebookSwitcher => self.notebook_switcher_shows(),
                NotesSidebarDialogOpener::NoteListFilter => self.note_list_filter_button_shows(),
                NotesSidebarDialogOpener::Row(key) | NotesSidebarDialogOpener::RowMenu(key) => {
                    (self.sidebars.notes_sidebar_dialog.as_ref())
                        .and_then(NotesSidebarDialog::deletes_note)
                        .is_some_and(|note| self.row_shows_note(key, note))
                }
            }
    }

    pub(super) fn notes_sidebar_dialog_applies_to_current_notebook(&self) -> bool {
        (self.sidebars.notes_sidebar_dialog.as_ref())
            .and_then(NotesSidebarDialog::asks_about_notebook)
            .is_none_or(|notebook| self.model.current_notebook() == Some(notebook))
    }

    fn notebook_switcher_shows(&self) -> bool {
        (self.sidebars.notebook_switcher.as_ref()).is_some_and(NotebookSwitcher::can_be_pressed)
    }

    fn note_list_filter_button_shows(&self) -> bool {
        (self.sidebars.notes_header.as_ref())
            .is_some_and(NotesSidebarHeader::shows_note_list_filter)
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
        matches!(
            NoteList::answer(press, rows).ask,
            Some(NoteListAsk::Menu { note: row_note, .. }) if row_note == note
        )
    }
}
