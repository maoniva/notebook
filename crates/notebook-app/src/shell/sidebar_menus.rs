use host_contract::HostRequest;
use notebook_editor::NoteListShows;
use notebook_editor::{Action, NamedAction};
use notebook_notes_sidebar::{
    CountedNotes, LibraryNotebooks, NoteDialogAsks, NoteListFilterMenuOffers, NotebookDialogKind,
    NotebookSwitcher, NotesSidebarControls, NotesSidebarMenu, NotesSidebarMenuItem, SwitcherPlace,
};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn make_notebook_switcher(&mut self) {
        if let Some(state) = &self.host_state {
            self.sidebars.notebook_switcher = Some(NotebookSwitcher::new(
                super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer),
            ));
        }
    }

    pub(super) fn place_notebook_switcher(&mut self, controls: Option<&NotesSidebarControls>) {
        let Some(switcher) = self.sidebars.notebook_switcher.as_mut() else {
            return;
        };
        let (Some(controls), Some(notebook)) = (controls, self.library.notebook()) else {
            switcher.hide();
            return;
        };
        let counted = match self.model.note_list_shows() {
            NoteListShows::Notes => CountedNotes::Notes(notebook.notes.len()),
            NoteListShows::RecentlyDeleted => {
                CountedNotes::Deleted(self.library.deleted_notes().len())
            }
        };
        switcher.place(
            SwitcherPlace {
                rect: controls.notebook_switcher(),
                width_at_rest: controls.notebook_switcher_at_rest().size.width,
                search_mode: controls.search_mode,
                name: &notebook.name,
                counted,
            },
            &mut self.fonts,
        );
    }

    /// Carries out the item chosen in a menu of the notes sidebar, which closes it.
    pub fn choose_in_notes_sidebar_menu(&mut self, item: NotesSidebarMenuItem) {
        let time = self.last_event_time;
        self.sidebars.notes_sidebar_menu = None;
        self.requests.push(HostRequest::Frame);
        let action = match item {
            NotesSidebarMenuItem::Row(item) => {
                self.choose_in_note_row_menu(item);
                return;
            }
            NotesSidebarMenuItem::Notebook(notebook) => Action::SwitchNotebook(notebook),
            NotesSidebarMenuItem::NewNotebook => {
                return self.open_notebook_dialog(NotebookDialogKind::New, time);
            }
            NotesSidebarMenuItem::RenameNotebook => {
                return self.open_notebook_dialog(NotebookDialogKind::Rename, time);
            }
            NotesSidebarMenuItem::DeleteNotebook => {
                return self.open_notebook_dialog(NotebookDialogKind::Delete, time);
            }
            NotesSidebarMenuItem::NoteOrder(order) => {
                Action::Named(NamedAction::SetNoteOrder(order))
            }
            NotesSidebarMenuItem::RecentlyDeleted => {
                Action::Named(match self.model.note_list_shows() {
                    NoteListShows::Notes => NamedAction::ShowRecentlyDeleted,
                    NoteListShows::RecentlyDeleted => NamedAction::ShowNotes,
                })
            }
            NotesSidebarMenuItem::DeleteAll => {
                return self.open_note_dialog(NoteDialogAsks::DeleteAll);
            }
        };
        self.end_composition_for_own_change();
        self.apply_action(action, time);
    }

    /// Forgets the menus of the notes sidebar once one closes.
    pub fn forget_notes_sidebar_menus(&mut self) {
        self.forget_note_row_menu();
        if self.sidebars.notes_sidebar_menu.take().is_some() {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn open_note_list_filter_menu(&mut self, by_key: bool) {
        let offers = NoteListFilterMenuOffers {
            current: self.model.note_order(),
            shows: self.model.note_list_shows(),
            any_deleted: !self.library.deleted_notes().is_empty(),
        };
        let menu = self
            .sidebars
            .notes_header
            .as_ref()
            .and_then(|header| header.note_list_filter_menu(offers, by_key));
        self.show_notes_sidebar_menu(menu);
    }

    pub(super) fn open_switcher_menu(&mut self, by_key: bool) {
        let notebooks = self.library.notebooks();
        let current = self.model.current_notebook();
        let menu = self
            .sidebars
            .notebook_switcher
            .as_ref()
            .and_then(|switcher| {
                switcher.menu(
                    LibraryNotebooks {
                        all: &notebooks,
                        current,
                    },
                    by_key,
                )
            });
        self.show_notes_sidebar_menu(menu);
    }

    fn show_notes_sidebar_menu(&mut self, menu: Option<NotesSidebarMenu>) {
        if menu.is_some() {
            self.sidebars.notes_sidebar_menu = menu;
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn close_open_menu(&mut self) {
        self.close_note_actions();
        self.forget_notes_sidebar_menus();
        self.forget_menus_over_text();
    }

    pub(super) fn close_menus_and_dialogs_of_sidebars(&mut self) {
        self.close_open_menu();
        self.sidebars.notes_sidebar_dialog = None;
        self.sidebars.note_actions = None;
        self.sidebars.note_actions_asks = None;
    }
}
