use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{EventOutcome, HostEvent, HostRequest, HostTime};
use notebook_editor::NoteListShows;
use notebook_notes_sidebar::{
    CountedNotes, HeaderAsk, LibraryNotebooks, NoteDialogAsks, NoteOrderMenuOffers,
    NotebookDialogKind, NotebookSwitcher, SwitcherChoice, SwitcherPlace,
};

use interface_kit::MenuOpened;

use super::NotebookApp;

impl NotebookApp {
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
        sync_status_band: f32,
        time: HostTime,
    ) {
        let Some(state) = self.host_state else {
            return;
        };
        let search_answer = self.search_rows().map(|rows| rows.len());
        let Some(switcher) = self.sidebars.notebook_switcher.as_mut() else {
            return;
        };
        let (Some(place), Some(notebook)) = (place, self.library.notebook()) else {
            switcher.hide(time);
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
            sync_status_band,
        };
        if self.sidebars.strip.is_some() {
            let scrolled = self
                .sidebars
                .note_list
                .as_ref()
                .map_or(0.0, notebook_notes_sidebar::NoteList::offset);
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
        if let Some(outcome) = self.note_actions_take_event(event) {
            return Some(outcome);
        }
        if let Some(response) = self
            .sidebars
            .note_row_menu
            .as_mut()
            .and_then(|menu| menu.handle_event(event))
        {
            if response.redraw {
                self.requests.push(HostRequest::Frame);
            }
            if let Some(ask) = response.ask {
                self.take_note_list_ask(ask, event.time);
            }
            return response.taken.then_some(EventOutcome::Handled);
        }
        if let Some(response) = self
            .sidebars
            .notebook_switcher
            .as_mut()
            .and_then(|switcher| switcher.menu_takes_event(event))
        {
            let action = match response.choice {
                Some(SwitcherChoice::Action(action)) => Some(action),
                Some(SwitcherChoice::NewNotebook) => {
                    self.open_notebook_dialog(NotebookDialogKind::New, event.time);
                    None
                }
                Some(SwitcherChoice::RenameNotebook) => {
                    self.open_notebook_dialog(NotebookDialogKind::Rename, event.time);
                    None
                }
                Some(SwitcherChoice::DeleteNotebook) => {
                    self.open_notebook_dialog(NotebookDialogKind::Delete, event.time);
                    None
                }
                None => None,
            };
            return self.follow_menu_choice(response.redraw, action, (response.taken, event.time));
        }
        let response = self
            .sidebars
            .notes_header
            .as_mut()?
            .menu_takes_event(event)?;
        if response.ask == Some(HeaderAsk::DeleteAll) {
            self.open_note_dialog(NoteDialogAsks::DeleteAll, event.time);
        }
        self.follow_menu_choice(
            response.redraw,
            response.action.map(notebook_editor::Action::Named),
            (response.taken, event.time),
        )
    }

    fn follow_menu_choice(
        &mut self,
        redraw: bool,
        action: Option<notebook_editor::Action>,
        (taken, time): (bool, HostTime),
    ) -> Option<EventOutcome> {
        if redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(action) = action {
            self.end_composition_for_own_change();
            self.apply_action(action, time);
        }
        taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn open_note_order_menu(&mut self, by_key: bool, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let offers = NoteOrderMenuOffers {
            current: self.model.note_order(),
            shows: self.model.note_list_shows(),
            any_deleted: !self.library.deleted_notes().is_empty(),
        };
        let within = Rect::new(Point::new(0.0, 0.0), state.area.size);
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            header.open_note_order_menu(
                (offers, within),
                MenuOpened { by_key, time },
                &mut self.fonts,
            );
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn notebook_switcher_takes_press(
        &mut self,
        event: &HostEvent,
    ) -> Option<EventOutcome> {
        let pressed = self
            .sidebars
            .notebook_switcher
            .as_ref()
            .is_some_and(|switcher| switcher.is_pressed_by(event));
        if !pressed {
            return None;
        }
        self.open_switcher_menu(false, event.time);
        Some(EventOutcome::Handled)
    }

    pub(super) fn open_switcher_menu(&mut self, by_key: bool, time: HostTime) {
        let notebooks = self.library.notebooks();
        let current = self.model.current_notebook();
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            let notebooks = LibraryNotebooks {
                all: &notebooks,
                current,
            };
            switcher.open_menu(notebooks, MenuOpened { by_key, time }, &mut self.fonts);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn close_open_menu(&mut self) {
        let time = self.last_event_time;
        if self.sidebars.note_actions.close(time) {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut()
            && switcher.menu_is_open()
        {
            switcher.close_menu(time);
            self.requests.push(HostRequest::Frame);
        }
        if let Some(header) = self.sidebars.notes_header.as_mut()
            && header.menu_is_open()
        {
            header.close_menu(time);
            self.requests.push(HostRequest::Frame);
        }
        if let Some(menu) = self.sidebars.note_row_menu.as_mut()
            && menu.is_open()
        {
            menu.close(time);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn open_menu_contains(&self, point: Point) -> bool {
        self.sidebars.note_actions.contains(point)
            || self
                .sidebars
                .notebook_switcher
                .as_ref()
                .is_some_and(|switcher| switcher.menu_contains(point))
            || self
                .sidebars
                .notes_header
                .as_ref()
                .is_some_and(|header| header.menu_contains(point))
            || self
                .sidebars
                .note_row_menu
                .as_ref()
                .is_some_and(|menu| menu.contains(point))
    }

    pub(super) fn draw_open_menu(&self, time: HostTime, display_list: &mut DisplayList) {
        self.sidebars.note_actions.draw(time, display_list);
        if let Some(switcher) = self.sidebars.notebook_switcher.as_ref() {
            switcher.draw_menu(time, display_list);
        }
        if let Some(header) = self.sidebars.notes_header.as_ref() {
            header.draw_menu(time, display_list);
        }
        if let Some(menu) = self.sidebars.note_row_menu.as_ref() {
            menu.draw(time, display_list);
        }
    }
}
