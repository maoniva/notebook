use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime};
use interface_kit::{Eased, RowReveal, SidebarSide};
use notebook_editor::NoteListShows;
use notebook_library::OpenLibrary;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    FoundNote, NoteList, NoteListBands, NoteListLook, NoteListPlace, NoteListRows, NoteRow,
    NoteRowMenu, NoteRowPress, NotebookSwitcher, NotesSidebarDialog, NotesSidebarMenu, NotesSidebarHeader, NotesSidebarHeaderPlace, NotesSidebarLook,
    NotesSidebarMenuOpener, NotesSidebarOnStrip, SearchFieldPlace, SwitcherLook,
    strip_trailing_gutter,
};
use notebook_store::NoteSummary;
use reactive_values::{Reactive, Readable};

use super::NotebookShell;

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

    /// The values the note list's rows and look are worked out again by, made for them, each written as soon as what it
    /// counts changes.
    pub fn keep_note_list_revisions(&mut self) -> NoteListRevisions {
        let revisions = NoteListRevisions {
            rows: Reactive::new("note rows revision", self.note_rows_revision()),
            look: Reactive::new("note list look revision", self.note_list_look_revision()),
        };
        self.note_list_revisions = Some(revisions);
        revisions
    }

    fn write_note_list_revisions(&self) {
        if let Some(revisions) = self.note_list_revisions {
            revisions.rows.set(self.note_rows_revision());
            revisions.look.set(self.note_list_look_revision());
        }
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
        self.write_note_list_revisions();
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

    fn note_list_look_revision(&self) -> u64 {
        self.sidebars
            .note_list
            .as_ref()
            .map_or(0, NoteList::look_revision)
    }

    /// How the note list shows from `sources`, for its views, with the strip's fades drawn over it.
    #[must_use]
    pub fn note_list_look(&self, sources: NoteListLookSources) -> NoteListLook {
        let (Some(note_list), Some(paper)) = (self.sidebars.note_list.as_ref(), sources.paper)
        else {
            return NoteListLook::not_started();
        };
        let mut over_list = DisplayList::new();
        if let Some(fades) = sources.strip_fades {
            draw_strip_list_fades(fades, paper, &mut over_list);
        }
        let swipes = sources.primary_pointer == host_contract::PointerKind::Finger;
        let found_gone = self.search_found().map_or_else(Vec::new, |(_, gone)| gone);
        note_list
            .look(paper, swipes, over_list, found_gone)
            .with_row_menu(sources.row_menu)
            .with_menu(sources.menu)
            .with_dialog(sources.dialog)
    }

    /// Where the strip's fades lie over the note list, or `None` while it shows none.
    #[must_use]
    pub fn strip_list_fades(&self) -> Option<StripListFades> {
        let state = self
            .host_state
            .filter(|_| self.sidebars.strip.is_some() && self.notes_sidebar_shows())?;
        let place = self
            .notes_sidebar_place()
            .map(super::sidebars::place_in_own_coordinates)?;
        Some(StripListFades {
            room: place.content.overlap(place.shown)?,
            content: place.content,
            covered: state.area.covered,
        })
    }

    /// The menu open on a row of the note list.
    #[must_use]
    pub fn note_row_menu(&self) -> Option<NoteRowMenu> {
        self.sidebars.note_row_menu.clone()
    }

    /// The menu open in the notes sidebar.
    #[must_use]
    pub fn notes_sidebar_menu(&self) -> Option<NotesSidebarMenu> {
        self.sidebars.notes_sidebar_menu.clone()
    }

    /// The dialog open over the notes sidebar.
    #[must_use]
    pub fn notes_sidebar_dialog(&self) -> Option<NotesSidebarDialog> {
        self.sidebars.notes_sidebar_dialog.clone()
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
        self.write_note_list_revisions();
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

    pub(super) fn notes_sidebar_shows(&self) -> bool {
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

/// The values that count changes of the note list's rows and of the rest of its look.
#[derive(Clone, Copy, Debug)]
pub struct NoteListRevisions {
    /// Changes each time the rows do.
    pub rows: Reactive<u64>,
    /// Changes each time the note list's part of its look does.
    pub look: Reactive<u64>,
}

/// What the note list's look is made from besides the note list itself.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteListLookSources {
    /// The sidebar's paper, or `None` before the host's first state.
    pub paper: Option<Colour>,
    /// The host's primary pointer, whose rows are swiped when it is a finger.
    pub primary_pointer: host_contract::PointerKind,
    /// Where the strip's fades lie over it.
    pub strip_fades: Option<StripListFades>,
    /// The menu open on a row.
    pub row_menu: Option<NoteRowMenu>,
    /// The menu open in the notes sidebar.
    pub menu: Option<NotesSidebarMenu>,
    /// The dialog open over the notes sidebar.
    pub dialog: Option<NotesSidebarDialog>,
}

/// Where the strip's fades lie over the note list: across the `room` the sidebar shows of its `content`, below the
/// platform's band at the top and above its band at the bottom, as `covered` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripListFades {
    room: Rect,
    content: Rect,
    covered: geometry::Insets,
}

fn draw_strip_list_fades(fades: StripListFades, paper: Colour, display_list: &mut DisplayList) {
    let StripListFades {
        room,
        content,
        covered,
    } = fades;
    let top_depth = covered.top + STRIP_FADE_BELOW_COVERED_TOP;
    let bottom_depth = covered.bottom + STRIP_FADE_ABOVE_COVERED_BOTTOM;
    let (left, width) = (room.origin.x, room.size.width);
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

pub(super) fn note_list_rows<'a>(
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
