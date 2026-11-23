use drawing::{Colour, DisplayList};
use host_contract::{EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent};
use interface_kit::{ControlDescriptions, ControlId, SidebarPlace, SidebarSide};
use notebook_editor::NoteListShows;
use notebook_library::OpenLibrary;
use notebook_notes_sidebar::{
    HeaderAsk, NoteList, NoteListPlace, NoteListRows, NotesSidebarHeader, NotesSidebarHeaderPlace,
    SearchField, SearchRow, SyncStatusLine,
};

use super::NotebookApp;
use super::toolbar::theme_for;

const SHOWN_PROGRESS: f32 = 0.001;

impl NotebookApp {
    /// The note list's scrolled place, or `None` while the notes sidebar shows none of it.
    ///
    /// A host sees the note list's scroller only where it owns its scrollers, so this is how a script reads it
    /// elsewhere.
    #[must_use]
    pub fn note_list_offset(&self) -> Option<f64> {
        self.sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
            .map(NoteList::offset)
    }

    pub(super) fn make_note_list(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let mut note_list = NoteList::new(theme_for(state), state.abilities.key_conventions);
        note_list.handle_event(
            &HostEvent {
                time,
                kind: HostEventKind::StateChanged(state),
            },
            NoteListRows::Notes(&[]),
        );
        self.sidebars.note_list = Some(note_list);
        self.sidebars.notes_header = Some(NotesSidebarHeader::new(theme_for(state)));
        self.sidebars.search_field = Some(SearchField::new(theme_for(state)));
        self.sidebars.sync_status_line = Some(SyncStatusLine::new(theme_for(state)));
        self.keep_note_list_in_place(time);
    }

    pub(super) fn keep_note_list_in_place(&mut self, time: HostTime) {
        let shows = self.notes_sidebar_shows();
        let shown_place = self.notes_sidebar_place().filter(|_| shows);
        let sync_status_band = self.place_sync_status_line(shown_place);
        self.place_notebook_switcher(shown_place, sync_status_band, time);
        let Some(place) = self.notes_sidebar_place() else {
            return;
        };
        self.place_notes_header(place, shows, time);
        let opening = self.model.open_sidebars().notes;
        if let Some(field) = self.sidebars.search_field.as_mut() {
            if shows || opening {
                field.place(
                    (place.content, NoteList::search_field_top(place.content)),
                    place.shown,
                    &mut self.fonts,
                );
            } else {
                field.hide();
            }
        }
        let now = self.launch_time.after(self.last_event_time.0);
        let note_read = self.note_read();
        let search_rows = self.search_rows();
        let rows = note_list_rows(
            &self.library,
            self.model.note_list_shows(),
            search_rows.as_deref(),
        );
        let Some(note_list) = self.sidebars.note_list.as_mut() else {
            return;
        };
        if !shows {
            note_list.hide();
            return;
        }
        note_list.place(
            NoteListPlace {
                content: place.content,
                shown: place.shown,
                sync_status_band,
            },
            rows.len(),
        );
        note_list.give_rows((rows, self.model.note_order()), now, &mut self.fonts);
        if note_list.follow_note_read((note_read, rows), time) {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn place_notes_header(&mut self, place: SidebarPlace, shows: bool, time: HostTime) {
        let buttons_top = self.sidebars.sidebars.as_ref().and_then(|sidebars| {
            sidebars
                .button_place(SidebarSide::Left)
                .map(|button| button.origin.y)
        });
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            match buttons_top.filter(|_| shows) {
                Some(buttons_top) => header.place(NotesSidebarHeaderPlace {
                    content: place.content,
                    shown: place.shown,
                    buttons_top,
                }),
                None => header.hide(time),
            }
        }
    }

    pub(super) fn note_list_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let search_rows = self.search_rows();
        let rows = note_list_rows(
            &self.library,
            self.model.note_list_shows(),
            search_rows.as_deref(),
        );
        let note_list = self.sidebars.note_list.as_mut()?;
        let response = note_list.handle_event(event, rows);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        let acted = response.action.is_some() || response.ask.is_some();
        if let Some(action) = response.action {
            self.end_composition_for_own_change();
            self.apply_action(action, event.time);
        }
        if let Some(ask) = response.ask {
            self.take_note_list_ask(ask, event.time);
        }
        if response.redraw || acted {
            self.keep_note_list_in_place(event.time);
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn notes_header_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        let response = self.sidebars.notes_header.as_mut()?.handle_pointer(pointer);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(action) = response.action {
            self.end_composition_for_own_change();
            let outcome = self.run_action(action, time);
            self.keep_note_list_in_place(time);
            return Some(outcome);
        }
        if response.ask == Some(HeaderAsk::OpenNoteOrderMenu) {
            self.open_note_order_menu(false, time);
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn advance_note_list(&mut self, time: HostTime) {
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.advance(time);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            switcher.advance(time);
        }
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            header.advance(time);
        }
        if self
            .sidebars
            .note_row_menu
            .as_mut()
            .is_some_and(|menu| menu.advance(time))
        {
            self.sidebars.note_row_menu = None;
        }
        self.sidebars.note_actions.advance(time);
        self.keep_note_list_in_place(time);
    }

    pub(super) fn note_list_wake_at(&self) -> Option<HostTime> {
        self.sidebars.note_list.as_ref().and_then(NoteList::wake_at)
    }

    pub(super) fn drain_note_list_requests(&mut self) {
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.drain_requests(&mut self.requests);
        }
        if let Some(menu) = self.sidebars.note_row_menu.as_mut() {
            menu.drain_requests(&mut self.requests);
        }
    }

    pub(super) fn draw_note_list(&self, paper: Colour, display_list: &mut DisplayList) {
        if let Some(note_list) = self
            .sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
        {
            note_list.draw(paper, display_list);
        }
        if let Some(header) = self.sidebars.notes_header.as_ref() {
            header.draw(display_list);
        }
        if let Some(field) = self.sidebars.search_field.as_ref() {
            field.draw(display_list);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_ref() {
            switcher.draw(display_list);
        }
        if let Some(line) = self.sidebars.sync_status_line.as_ref() {
            line.draw(display_list);
        }
    }

    pub(super) fn describe_note_list(
        &self,
        sidebar: ControlId,
        descriptions: &mut ControlDescriptions,
    ) {
        if let Some(header) = self.sidebars.notes_header.as_ref() {
            header.describe(sidebar, descriptions);
        }
        if let Some(field) = self.sidebars.search_field.as_ref() {
            field.describe(sidebar, descriptions);
        }
        if let Some(note_list) = self
            .sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
        {
            note_list.describe(sidebar, descriptions);
        }
        if let Some(menu) = self.sidebars.note_row_menu.as_ref() {
            menu.describe(sidebar, descriptions);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_ref() {
            switcher.describe(sidebar, descriptions);
        }
        if let Some(line) = self.sidebars.sync_status_line.as_ref() {
            line.describe(sidebar, descriptions);
        }
    }

    fn notes_sidebar_shows(&self) -> bool {
        self.notes_sidebar_place()
            .is_some_and(|place| place.progress > SHOWN_PROGRESS)
    }

    fn note_read(&self) -> Option<usize> {
        let anchor = self.view.as_ref()?.viewport_anchor()?;
        let note = self.library.loaded_note_block(anchor.block)?.note;
        self.library
            .notebook()?
            .notes
            .iter()
            .position(|summary| summary.id == note)
    }
}

fn note_list_rows<'a>(
    library: &'a OpenLibrary,
    shows: NoteListShows,
    search_rows: Option<&'a [SearchRow]>,
) -> NoteListRows<'a> {
    let notes = library
        .notebook()
        .map_or(&[][..], |notebook| notebook.notes.as_slice());
    match (shows, search_rows) {
        (NoteListShows::Notes, Some(rows)) => NoteListRows::Searched { notes, rows },
        (NoteListShows::Notes, None) => NoteListRows::Notes(notes),
        (NoteListShows::RecentlyDeleted, _) => NoteListRows::Deleted(library.deleted_notes()),
    }
}
