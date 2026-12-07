use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{EventOutcome, HostEvent, HostRequest, HostTime};
use notebook_editor::NoteListShows;
use notebook_editor::{Action, NamedAction};
use notebook_notes_sidebar::{
    CountedNotes, LibraryNotebooks, NoteDialogAsks, NoteOrderMenuOffers, NotebookDialogKind,
    NotebookSwitcher, NotesSidebarMenu, NotesSidebarMenuItem, SwitcherPlace,
};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn make_notebook_switcher(&mut self) {
        if let Some(state) = self.host_state {
            self.sidebars.notebook_switcher = Some(NotebookSwitcher::new(
                super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer),
            ));
        }
    }

    pub(super) fn place_notebook_switcher(
        &mut self,
        place: Option<interface_kit::SidebarPlace>,
    ) {
        let Some(state) = self.host_state else {
            return;
        };
        let search_answer = self
            .search_found()
            .map(|(found, gone)| found.len() - gone.len());
        let scrolled = self.scrolled_note_list();
        let Some(switcher) = self.sidebars.notebook_switcher.as_mut() else {
            return;
        };
        let (Some(place), Some(notebook)) = (place, self.library.notebook()) else {
            switcher.hide();
            return;
        };
        let name = notebook.name.as_str();
        let counted = match self.model.note_list_shows() {
            NoteListShows::Notes => search_answer.map_or(
                CountedNotes::Notes(notebook.notes.len()),
                CountedNotes::SearchHits,
            ),
            NoteListShows::RecentlyDeleted => {
                CountedNotes::Deleted(self.library.deleted_notes().len())
            }
        };
        let switcher_place = SwitcherPlace {
            content: place.content,
            shown: place.shown,
            within: Rect::new(Point::new(0.0, 0.0), state.area.size),
            name,
            counted,
        };
        if self.sidebars.strip.is_some() {
            switcher.place_as_title(
                notebook_notes_sidebar::TitlePlace {
                    switcher: switcher_place,
                    covered_top: state.area.covered.top,
                    scrolled,
                },
                &mut self.fonts,
            );
        } else {
            switcher.place(switcher_place, &mut self.fonts);
        }
    }

    pub(super) fn open_menu_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        self.note_actions_take_event(event)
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
                Action::Named(NamedAction::ShowRecentlyDeleted)
            }
            NotesSidebarMenuItem::BackToNotes => Action::Named(NamedAction::ShowNotes),
            NotesSidebarMenuItem::DeleteAll => {
                return self.open_note_dialog(NoteDialogAsks::DeleteAll, time);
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

    pub(super) fn open_note_order_menu(&mut self, by_key: bool) {
        let offers = NoteOrderMenuOffers {
            current: self.model.note_order(),
            shows: self.model.note_list_shows(),
            any_deleted: !self.library.deleted_notes().is_empty(),
        };
        let menu = self
            .sidebars
            .notes_header
            .as_ref()
            .and_then(|header| header.note_order_menu(offers, by_key));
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
        let time = self.last_event_time;
        if self.sidebars.note_actions.close(time) {
            self.requests.push(HostRequest::Frame);
        }
        self.forget_notes_sidebar_menus();
    }

    pub(super) fn open_menu_contains(&self, point: Point) -> bool {
        self.sidebars.note_actions.contains(point)
    }

    pub(super) fn draw_open_menu(&self, time: HostTime, display_list: &mut DisplayList) {
        self.sidebars.note_actions.draw(time, display_list);
    }
}
