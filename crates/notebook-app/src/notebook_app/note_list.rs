use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent};
use interface_kit::{ControlDescriptions, ControlId, Eased, SidebarSide};
use notebook_editor::NoteListShows;
use notebook_library::OpenLibrary;
use notebook_notes_sidebar::{
    HeaderAsk, NoteList, NoteListBands, NoteListPlace, NoteListRows, NotesSidebarHeader,
    NotesSidebarHeaderPlace, NotesSidebarOnStrip, SearchField, SearchRow, SyncStatusLine,
    strip_trailing_gutter,
};
use notebook_store::NoteSummary;

use super::NotebookApp;
use super::toolbar::theme_for;
use crate::theme::{
    FOOT_FOLLOWS_KEYBOARD, STRIP_FADE_ABOVE_COVERED_BOTTOM, STRIP_FADE_BELOW_COVERED_TOP,
};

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
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let mut note_list = NoteList::new(
            theme,
            state.abilities.key_conventions,
            state.abilities.primary_pointer,
        );
        note_list.handle_event(
            &HostEvent {
                time,
                kind: HostEventKind::StateChanged(state),
            },
            NoteListRows::Notes(&[]),
        );
        self.sidebars.note_list = Some(note_list);
        self.sidebars.notes_sidebar_put_away = false;
        self.sidebars.notes_header = Some(NotesSidebarHeader::new(theme));
        self.sidebars.search_field = Some(SearchField::new(theme));
        self.sidebars.sync_status_line = Some(SyncStatusLine::new(theme));
        self.keep_note_list_in_place(time);
    }

    pub(super) fn keep_note_list_in_place(&mut self, time: HostTime) {
        self.keep_note_list_in_place_showing(time, None);
    }

    pub(super) fn keep_note_list_in_place_showing(
        &mut self,
        time: HostTime,
        sample_notes: Option<&[NoteSummary]>,
    ) {
        let marked_row_moved = self.place_note_list(time, sample_notes);
        if marked_row_moved {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn place_note_list(&mut self, time: HostTime, sample_notes: Option<&[NoteSummary]>) -> bool {
        let shows = self.notes_sidebar_shows();
        let stays_put_away =
            !shows && !self.model.open_sidebars().notes && self.sidebars.strip.is_none();
        if stays_put_away && self.sidebars.notes_sidebar_put_away {
            return false;
        }
        self.sidebars.notes_sidebar_put_away = stays_put_away;
        let Some(place) = self.notes_sidebar_place() else {
            self.place_sync_status_line(None, None);
            self.place_notebook_switcher(None, 0.0, time);
            return false;
        };
        let (on_strip, sync_status_band) =
            self.place_sync_status_line_and_switcher(place, shows, time);
        self.place_notes_header_and_search_field((place, on_strip), shows, time);
        let now = self.wall_time(self.last_event_time);
        let note_read = self.note_read();
        let search_rows = self.search_rows();
        let rows = sample_notes.map_or_else(
            || {
                note_list_rows(
                    &self.library,
                    self.model.note_list_shows(),
                    search_rows.as_deref(),
                )
            },
            NoteListRows::Notes,
        );
        let notebook_scroller_first = self.view.is_none()
            && self.host_state.is_some_and(|state| {
                state.abilities.scrolling == host_contract::Scrolling::HostScroller
            });
        let Some(note_list) = self.sidebars.note_list.as_mut() else {
            return false;
        };
        if !shows {
            note_list.hide();
            return false;
        }
        if notebook_scroller_first {
            return false;
        }
        note_list.place(
            NoteListPlace {
                content: place.content,
                shown: place.shown,
                sync_status_band,
                bands: on_strip.map_or(NoteListBands::Beside, |room| room.list_bands()),
            },
            rows.len(),
        );
        note_list.give_rows((rows, self.model.note_order()), now, &mut self.fonts);
        note_list.follow_note_read(note_read, rows, time)
    }

    fn place_sync_status_line_and_switcher(
        &mut self,
        place: interface_kit::SidebarPlace,
        shows: bool,
        time: HostTime,
    ) -> (Option<NotesSidebarOnStrip>, f32) {
        let on_strip = self.notes_sidebar_on_strip(place.content, time);
        let switcher_place = shows.then_some(place);
        let sync_status_band =
            self.place_sync_status_line(switcher_place, on_strip.map(|room| room.foot()));
        let on_strip = on_strip.map(|room| NotesSidebarOnStrip {
            sync_status_band,
            ..room
        });
        let switcher_band = if on_strip.is_some() {
            0.0
        } else {
            sync_status_band
        };
        self.place_notebook_switcher(switcher_place, switcher_band, time);
        (on_strip, sync_status_band)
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
        if let Some(haptic) = response.haptic {
            self.play_haptic(haptic);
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
        let _marked_row_drawn_in_the_frame_being_drawn = self.place_note_list(time, None);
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
            self.draw_strip_list_fades(paper, display_list);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_ref() {
            switcher.draw(paper, display_list);
        }
        if let Some(header) = self.sidebars.notes_header.as_ref() {
            header.draw(display_list);
        }
        if let Some(field) = self.sidebars.search_field.as_ref() {
            field.draw(display_list);
        }
        if let Some(line) = self.sidebars.sync_status_line.as_ref() {
            line.draw(display_list);
        }
    }

    fn draw_strip_list_fades(&self, paper: Colour, display_list: &mut DisplayList) {
        let (Some(state), Some(place)) = (
            self.host_state.filter(|_| self.sidebars.strip.is_some()),
            self.notes_sidebar_place(),
        ) else {
            return;
        };
        let Some(room) = place.content.overlap(place.shown) else {
            return;
        };
        let covered = state.area.covered;
        let top_depth = covered.top + STRIP_FADE_BELOW_COVERED_TOP;
        let bottom_depth = covered.bottom + STRIP_FADE_ABOVE_COVERED_BOTTOM;
        let (left, width) = (room.origin.x, room.size.width);
        let content = place.content;
        display_list.push(DisplayItem::FillRectFadingDown {
            rect: Rect::new(
                Point::new(left, content.origin.y),
                Size::new(width, top_depth),
            ),
            colour: paper,
        });
        display_list.push(DisplayItem::FillRectFadingUp {
            rect: Rect::new(
                Point::new(left, content.origin.y + content.size.height - bottom_depth),
                Size::new(width, bottom_depth),
            ),
            colour: paper,
        });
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

    fn place_notes_header_and_search_field(
        &mut self,
        (place, on_strip): (interface_kit::SidebarPlace, Option<NotesSidebarOnStrip>),
        shows: bool,
        time: HostTime,
    ) {
        let buttons_top = self.sidebars.sidebars.as_ref().and_then(|sidebars| {
            sidebars
                .button_place(SidebarSide::Left)
                .map(|button| button.origin.y)
        });
        let scrolled = self
            .sidebars
            .note_list
            .as_ref()
            .map_or(0.0, NoteList::offset);
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            match buttons_top.filter(|_| shows) {
                _ if !shows => header.hide(time),
                _ if on_strip.is_some() => {
                    if let Some(room) = on_strip {
                        header.place_on_strip(room, place.shown, scrolled);
                    }
                }
                Some(buttons_top) => header.place(NotesSidebarHeaderPlace {
                    content: place.content,
                    shown: place.shown,
                    buttons_top,
                }),
                None => header.hide(time),
            }
        }
        let opening = self.model.open_sidebars().notes;
        if let Some(field) = self.sidebars.search_field.as_mut() {
            if let Some(room) = on_strip.filter(|_| shows || opening) {
                field.place_at(room.search_field(), place.shown, &mut self.fonts);
            } else if shows || opening {
                field.place(
                    (place.content, NoteList::search_field_top(place.content)),
                    place.shown,
                    &mut self.fonts,
                );
            } else {
                field.hide();
            }
        }
    }

    fn notes_sidebar_on_strip(
        &mut self,
        content: geometry::Rect,
        time: HostTime,
    ) -> Option<NotesSidebarOnStrip> {
        let state = self.host_state.filter(|_| self.sidebars.strip.is_some())?;
        let area = state.area;
        let keyboard = area.keyboard.map_or(0.0, |keyboard| {
            (area.size.height - keyboard.origin.y).max(0.0)
        });
        let rising = self
            .sidebars
            .strip_keyboard
            .get_or_insert_with(|| Eased::still_easing(f64::from(keyboard), FOOT_FOLLOWS_KEYBOARD));
        if rising.goal().total_cmp(&f64::from(keyboard)).is_ne() {
            rising.head_for(f64::from(keyboard), time);
        }
        if !rising.is_still(time) {
            self.requests.push(HostRequest::Frame);
        }
        Some(NotesSidebarOnStrip {
            content,
            covered_top: area.covered.top,
            covered_bottom: area.covered.bottom,
            keyboard: geometry::pixels_from_f64(rising.value(time)),
            trailing_gutter: strip_trailing_gutter(&theme_for(state)),
            sync_status_band: 0.0,
        })
    }

    pub(super) fn note_list_claims_finger(&self, pointer: &PointerEvent) -> bool {
        self.sidebars
            .note_list
            .as_ref()
            .is_some_and(|note_list| note_list.finger_leans_into_swipe(pointer))
    }

    fn notes_sidebar_shows(&self) -> bool {
        self.notes_sidebar_place()
            .is_some_and(|place| place.shows())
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
