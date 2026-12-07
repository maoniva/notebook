use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, Eased, RowReveal, SidebarSide,
};
use notebook_editor::NoteListShows;
use notebook_library::OpenLibrary;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    FoundNote, NoteList, NoteListAsk, NoteListBands, NoteListLook, NoteListPlace, NoteListRows,
    NoteRow, NoteRowPress, NotebookSwitcher, NotesSidebarDialogOpener, NotesSidebarHeader,
    NotesSidebarHeaderPlace, NotesSidebarLook, NotesSidebarMenuOpener, NotesSidebarOnStrip,
    SEARCH_FIELD, SearchFieldPlace, SwitcherLook, strip_trailing_gutter,
};
use notebook_store::NoteSummary;
use reactive_values::{Reactive, Readable};

use super::NotebookShell;
use super::describing::Described;

const HEADER_BUTTONS: [ControlId; 2] = [
    notebook_notes_sidebar::NOTE_ORDER_BUTTON,
    notebook_notes_sidebar::NEW_NOTE_BUTTON,
];
use super::toolbar::theme_for;
use crate::theme::{
    FOOT_FOLLOWS_KEYBOARD, STRIP_FADE_ABOVE_COVERED_BOTTOM, STRIP_FADE_BELOW_COVERED_TOP,
};

impl NotebookShell {
    /// The note list's scrolled place, or `None` while the notes sidebar shows none of it.
    ///
    /// A host sees the note list's scroller only where it owns its scrollers, so this is how a script reads it
    /// elsewhere.
    #[must_use]
    pub fn note_list_offset(&self) -> Option<f64> {
        self.note_list_offset
            .filter(|_| self.notes_sidebar_shows())
            .map(|offset| offset.get())
    }

    /// The value the note list's views keep how far it has scrolled in, made for them.
    pub fn keep_note_list_offset(&mut self) -> Reactive<f64> {
        let offset = Reactive::new("note list offset", 0.0);
        self.note_list_offset = Some(offset);
        offset
    }

    pub(super) fn scrolled_note_list(&self) -> f64 {
        self.note_list_offset.map_or(0.0, |offset| offset.get())
    }

    pub(super) fn make_note_list(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        self.sidebars.note_list = Some(NoteList::new(
            theme,
            state.abilities.key_conventions,
            state.abilities.primary_pointer,
        ));
        self.sidebars.notes_sidebar_put_away = false;
        self.sidebars.notes_header = Some(NotesSidebarHeader::new(theme));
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
        let Some(place) = self
            .notes_sidebar_place()
            .map(super::sidebars::place_in_own_coordinates)
        else {
            self.place_notebook_switcher(None);
            return false;
        };
        let on_strip = self.notes_sidebar_on_strip(place.content, time);
        self.place_notebook_switcher(shows.then_some(place));
        self.place_notes_header_and_search_field((place, on_strip), shows);
        let now = self.wall_time(self.last_event_time);
        let note_read = self.note_read();
        let search_found = self.search_found();
        let rows = sample_notes.map_or_else(
            || {
                note_list_rows(
                    &self.library,
                    self.model.note_list_shows(),
                    search_found.as_ref(),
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
                bands: on_strip.map_or(NoteListBands::Beside, |room| room.list_bands()),
            },
            rows.len(),
        );
        note_list.give_rows((rows, self.model.note_order()), now, &mut self.fonts);
        note_list.follow_note_read(note_read, rows)
    }

    /// Takes a press on the note list, which its views sent: going to a note, or what a row's action, swipe or menu
    /// asks.
    pub fn press_note_row(&mut self, press: NoteRowPress) {
        let time = self.last_event_time;
        let search_found = self.search_found();
        let rows = note_list_rows(
            &self.library,
            self.model.note_list_shows(),
            search_found.as_ref(),
        );
        let Some(answer) = self
            .sidebars
            .note_list
            .as_ref()
            .map(|note_list| note_list.answer(press, rows))
        else {
            return;
        };
        if let Some(action) = answer.action {
            self.end_composition_for_own_change();
            self.apply_action(action, time);
        }
        if let Some(ask) = answer.ask {
            self.take_note_list_ask(ask, time);
        }
        self.keep_note_list_in_place(time);
    }

    /// The note list's rows, for its views.
    #[must_use]
    pub fn note_rows(&self) -> Vec<NoteRow> {
        self.sidebars
            .note_list
            .as_ref()
            .map_or_else(Vec::new, |note_list| note_list.rows().to_vec())
    }

    /// A number that changes each time the note list's rows do.
    #[must_use]
    pub fn note_rows_revision(&self) -> u64 {
        self.sidebars
            .note_list
            .as_ref()
            .map_or(0, NoteList::rows_revision)
    }

    /// The key of the note list's marked row, for its views.
    #[must_use]
    pub fn marked_note_row(&self) -> Option<u64> {
        self.sidebars.note_list.as_ref().and_then(NoteList::marked)
    }

    /// The note list's row its views reveal.
    #[must_use]
    pub fn revealed_note_row(&self) -> Option<RowReveal> {
        self.sidebars
            .note_list
            .as_ref()
            .and_then(NoteList::revealed)
    }

    /// The note list's row its views glide into its place.
    #[must_use]
    pub fn glided_note_row(&self) -> Option<interface_kit::RowGlide> {
        self.sidebars.note_list.as_ref().and_then(NoteList::glided)
    }

    /// How the note list shows, for its views, with the strip's fades drawn over it.
    #[must_use]
    pub fn note_list_look(&self) -> NoteListLook {
        let (Some(note_list), Some(state)) = (self.sidebars.note_list.as_ref(), self.host_state)
        else {
            return NoteListLook::not_started();
        };
        let paper = self.bounced_picture(state).theme.paper;
        let mut over_list = DisplayList::new();
        if self.notes_sidebar_shows() {
            self.draw_strip_list_fades(paper, &mut over_list);
        }
        let swipes = state.abilities.primary_pointer == host_contract::PointerKind::Finger;
        let found_gone = self.search_found().map_or_else(Vec::new, |(_, gone)| gone);
        note_list
            .look(paper, swipes, over_list, found_gone)
            .with_row_menu(self.sidebars.note_row_menu.clone())
            .with_menu(self.sidebars.notes_sidebar_menu.clone())
            .with_dialog(self.sidebars.notes_sidebar_dialog.clone())
    }

    /// Runs the press of New Note in the notes sidebar's header, which its views sent.
    pub fn press_new_note_in_header(&mut self) {
        let time = self.last_event_time;
        self.end_composition_for_own_change();
        let _ = self.run_action(notebook_editor::NamedAction::NewNote, time);
        self.keep_note_list_in_place(time);
    }

    /// Opens the note order menu, as a press of its button in the notes sidebar's header, which its views sent, does.
    pub fn press_note_order_in_header(&mut self) {
        self.open_note_order_menu(false);
    }

    /// Opens the notebook switcher's menu, as a press on it, which the notes sidebar's views sent, does.
    pub fn press_notebook_switcher(&mut self) {
        self.open_switcher_menu(false);
    }

    /// How the notebook switcher shows, for the notes sidebar's views.
    #[must_use]
    pub fn notebook_switcher_look(&self) -> SwitcherLook {
        let paper = self
            .host_state
            .map_or(notebook_drawing::Theme::LIGHT.paper, |state| {
                self.bounced_picture(state).theme.paper
            });
        self.sidebars.notebook_switcher.as_ref().map_or_else(
            || NotebookSwitcher::new(interface_kit::Theme::LIGHT).look(paper, false),
            |switcher| {
                switcher.look(
                    paper,
                    self.notes_sidebar_menu_open(NotesSidebarMenuOpener::NotebookSwitcher),
                )
            },
        )
    }

    /// How the notes sidebar shows, for its views.
    #[must_use]
    pub fn notes_sidebar_look(&self) -> NotesSidebarLook {
        let opacity = self.sidebar_opacity(notebook_editor::Sidebar::Notes);
        let strip_backing = self.strip_backing();
        self.sidebars
            .notes_header
            .as_ref()
            .map_or(NotesSidebarLook::HIDDEN, |header| NotesSidebarLook {
                strip_backing,
                ..header.look(
                    opacity,
                    self.sidebars.search_field,
                    self.notes_sidebar_menu_open(NotesSidebarMenuOpener::NoteOrder),
                )
            })
    }

    pub(super) fn advance_note_list(&mut self, time: HostTime) {
        let _marked_row_drawn_in_the_frame_being_drawn = self.place_note_list(time, None);
    }

    fn draw_strip_list_fades(&self, paper: Colour, display_list: &mut DisplayList) {
        let (Some(state), Some(place)) = (
            self.host_state.filter(|_| self.sidebars.strip.is_some()),
            self.notes_sidebar_place()
                .map(super::sidebars::place_in_own_coordinates),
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
        described: Described,
        descriptions: &mut ControlDescriptions,
    ) {
        let views = if described == Described::WithViews {
            self.views_described.as_slice()
        } else {
            &[]
        };
        let in_header =
            |description: &&ControlDescription| HEADER_BUTTONS.contains(&description.id);
        let in_search_field = |description: &&ControlDescription| {
            description.id == SEARCH_FIELD || description.parent == Some(SEARCH_FIELD)
        };
        for description in views.iter().filter(in_header) {
            descriptions.push(description.clone());
        }
        for description in views.iter().filter(in_search_field) {
            descriptions.push(description.clone());
        }
        for description in views
            .iter()
            .filter(|description| !in_header(description) && !in_search_field(description))
        {
            descriptions.push(description.clone());
        }
    }

    fn place_notes_header_and_search_field(
        &mut self,
        (place, on_strip): (interface_kit::SidebarPlace, Option<NotesSidebarOnStrip>),
        shows: bool,
    ) {
        let buttons_top = self.sidebars.sidebars.as_ref().and_then(|sidebars| {
            sidebars
                .button_place(SidebarSide::Left)
                .map(|button| button.origin.y)
        });
        let scrolled = self.scrolled_note_list();
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            match buttons_top.filter(|_| shows) {
                _ if !shows => header.hide(),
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
                None => header.hide(),
            }
        }
        let opening = self.model.open_sidebars().notes;
        let theme = self
            .host_state
            .map(|state| interface_kit::Theme::LIGHT.for_pointer(state.abilities.primary_pointer));
        self.sidebars.search_field = match (on_strip, theme) {
            _ if !shows && !opening || self.sidebars.notes_header.is_none() => None,
            (Some(room), _) => Some(SearchFieldPlace {
                field: room.search_field(),
                shown: place.shown,
            }),
            (None, Some(theme)) => Some(SearchFieldPlace::below_header(
                place.content,
                NoteList::search_field_top(place.content),
                place.shown,
                &theme,
            )),
            (None, None) => None,
        };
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
            trailing_gutter: strip_trailing_gutter(),
        })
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
    search_found: Option<&'a (Vec<FoundNote>, Vec<NoteId>)>,
) -> NoteListRows<'a> {
    let notes = library
        .notebook()
        .map_or(&[][..], |notebook| notebook.notes.as_slice());
    match (shows, search_found) {
        (NoteListShows::Notes, Some((found, gone))) => {
            NoteListRows::Searched { notes, found, gone }
        }
        (NoteListShows::Notes, None) => NoteListRows::Notes(notes),
        (NoteListShows::RecentlyDeleted, _) => NoteListRows::Deleted(library.deleted_notes()),
    }
}

impl NotebookShell {
    /// Forgets a menu, calendar or dialog of the sidebars once the control it opened from has gone, as its views drop
    /// it then.
    pub fn forget_menus_of_openers_gone(&mut self) {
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
                    .and_then(notebook_notes_sidebar::NotesSidebarDialog::deletes_note)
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
    fn notes_sidebar_menu_open(&self, opener: NotesSidebarMenuOpener) -> bool {
        self.sidebars
            .notes_sidebar_menu
            .as_ref()
            .is_some_and(|menu| menu.opener == opener)
    }
}
