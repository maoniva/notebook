use geometry::Insets;
use host_contract::{HostRequest, HostState, HostTime};
use interface_kit::{RevealPace, RowReveal, SidebarSide};
use notebook_editor::{NamedAction, NoteListShows};
use notebook_library::OpenLibrary;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    FoundNote, NoteList, NoteListBands, NoteListLook, NoteListPlace, NoteListRows, NoteRow,
    NoteRowMenu, NoteRowPress, NotesSidebarButton, NotesSidebarDialog, NotesSidebarHeader,
    NotesSidebarHeaderPlace, NotesSidebarMenu, strip_room_above_rows,
};
use notebook_store::NoteSummary;
use reactive_values::{Reactive, Readable};

use super::NotebookShell;

use super::toolbar::theme_for;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum NoteListAwaits {
    #[default]
    Nothing,
    FirstCoveredParts,
}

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

    /// The values the note list's rows and look are worked out again by, made for them, both written each time the note
    /// list is placed, the only time its rows and look change, and as the warm-up puts the sidebars back.
    pub fn keep_note_list_revisions(&mut self) -> NoteListRevisions {
        let revisions = NoteListRevisions {
            rows: Reactive::new("note rows revision", self.note_rows_revision()),
            look: Reactive::new("note list look revision", self.note_list_look_revision()),
        };
        self.note_list_revisions = Some(revisions);
        revisions
    }

    pub(super) fn write_note_list_revisions(&self) {
        if let Some(revisions) = self.note_list_revisions {
            revisions.rows.set(self.note_rows_revision());
            revisions.look.set(self.note_list_look_revision());
        }
    }

    pub(super) fn make_note_list(&mut self, time: HostTime) {
        let Some(state) = &self.host_state else {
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
        let marked_row_moved = self.place_note_list_and_its_rows(time, sample_notes);
        self.head_note_list();
        self.give_a_search_its_own_offset();
        self.write_note_list_revisions();
        self.write_placed_notes_sidebar();
        marked_row_moved
    }

    fn head_note_list(&mut self) {
        let notebook = self.library.notebook();
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.head_with(
                notebook.map(|notebook| notebook.name.as_str()),
                &mut self.fonts,
            );
        }
    }

    fn give_a_search_its_own_offset(&mut self) {
        let (Some(note_list), Some(offset)) = (&self.sidebars.note_list, self.note_list_offset)
        else {
            return;
        };
        if !note_list.is_searched() {
            if let Some(left_at) = self.search.note_list_offset_before_search.take() {
                offset.set(left_at);
            }
        } else if self.search.note_list_offset_before_search.is_none() {
            self.search.note_list_offset_before_search = Some(offset.get());
            offset.set(0.0);
        }
    }

    fn place_note_list_and_its_rows(
        &mut self,
        time: HostTime,
        sample_notes: Option<&[NoteSummary]>,
    ) -> bool {
        let shows = self.notes_sidebar_shows();
        let stays_put_away =
            !shows && !self.model.open_sidebars().notes && self.sidebars.laid_out_strip().is_none();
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
        self.place_notes_sidebar_controls(place.content, shows, time);
        self.place_notes_header(place, shows);
        let bands = self.note_list_bands();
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
        let notebook_scroller_first = self.notebook_scroller_comes_first();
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
                bands,
            },
            rows.len(),
        );
        note_list.give_rows(
            (rows, self.model.note_order()),
            now,
            &self.sidebars.time_zone,
            &mut self.fonts,
        );
        note_list.follow_note_read(note_read, rows)
    }

    pub(super) fn keep_marked_row_clear_of_the_first_covered_parts(
        &mut self,
        state: &HostState,
        time: HostTime,
    ) {
        if state.area.covered == Insets::ZERO {
            return;
        }
        let awaited = std::mem::take(&mut self.sidebars.note_list_awaits);
        if awaited != NoteListAwaits::FirstCoveredParts {
            return;
        }
        self.keep_note_list_in_place(time);
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.reveal_marked_row(RevealPace::AtOnce);
        }
    }

    fn notebook_scroller_comes_first(&self) -> bool {
        self.view.is_none() && self.owns_scroller()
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
        let answer = NoteList::answer(press, rows);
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

    /// How opaque the notes sidebar is drawn now, from 0 to 255.
    #[must_use]
    pub fn notes_sidebar_opacity(&self) -> u8 {
        self.sidebar_opacity(notebook_editor::Sidebar::Notes)
    }

    /// How the note list shows from `sources`, for its views.
    #[must_use]
    pub fn note_list_look(&self, sources: NoteListLookSources) -> NoteListLook {
        let Some(note_list) = self.sidebars.note_list.as_ref().filter(|_| sources.started) else {
            return NoteListLook::not_started();
        };
        let swipes = sources.primary_pointer == host_contract::PointerKind::Finger;
        let found_gone = self.search_found().map_or_else(Vec::new, |(_, gone)| gone);
        note_list
            .look(swipes, found_gone)
            .with_row_menu(sources.row_menu)
            .with_menu(sources.notes_sidebar_menu)
            .with_dialog(sources.notes_sidebar_dialog)
    }

    /// The menu open on a row of the note list.
    #[must_use]
    pub const fn opened_note_row_menu(&self) -> Option<&NoteRowMenu> {
        self.sidebars.note_row_menu.as_ref()
    }

    /// The menu open in the notes sidebar.
    #[must_use]
    pub const fn opened_notes_sidebar_menu(&self) -> Option<&NotesSidebarMenu> {
        self.sidebars.notes_sidebar_menu.as_ref()
    }

    /// The dialog open over the notes sidebar.
    #[must_use]
    pub const fn opened_notes_sidebar_dialog(&self) -> Option<&NotesSidebarDialog> {
        self.sidebars.notes_sidebar_dialog.as_ref()
    }

    /// Does what a press of `button` in the notes sidebar does, which its views sent, by a key where `by_key` says so.
    pub fn press_button_of_notes_sidebar(&mut self, button: NotesSidebarButton, by_key: bool) {
        let time = self.last_event_time;
        match button {
            NotesSidebarButton::NoteListFilter => self.open_note_list_filter_menu(by_key),
            NotesSidebarButton::NotebookSwitcher => self.open_switcher_menu(by_key),
            NotesSidebarButton::Search => {
                let _ = self.run_action(NamedAction::StartSearch, time);
            }
            NotesSidebarButton::CloseSearch => self.leave_search(),
            NotesSidebarButton::NewNote => {
                self.end_composition_for_own_change();
                let _ = self.run_action(NamedAction::NewNote, time);
                self.keep_note_list_in_place(time);
            }
        }
    }

    pub(super) fn advance_note_list(&mut self, time: HostTime) {
        let _marked_row_drawn_in_the_frame_being_drawn = self.place_note_list(time, None);
    }

    fn covered_top_on_strip(&self) -> Option<f32> {
        self.sidebars.laid_out_strip()?;
        Some(self.host_state.as_ref()?.area.covered.top)
    }

    fn note_list_bands(&self) -> NoteListBands {
        let below = self
            .sidebars
            .controls
            .map_or(0.0, |controls| controls.room_below_rows());
        let covered_top = self.covered_top_on_strip();
        covered_top.map_or(NoteListBands::Beside { below }, |covered_top| {
            NoteListBands::Strip {
                above: strip_room_above_rows(covered_top),
                below,
            }
        })
    }

    fn place_notes_header(&mut self, place: interface_kit::SidebarPlace, shows: bool) {
        let buttons_top = self
            .sidebars
            .started_side_panels()
            .map(|panels| panels.button_place(SidebarSide::Left).origin.y);
        let covered_top = self.covered_top_on_strip();
        let Some(header) = self.sidebars.notes_header.as_mut() else {
            return;
        };
        match (covered_top, buttons_top) {
            _ if !shows => header.hide(),
            (Some(covered_top), _) => {
                header.place_on_strip(place.content, place.shown, covered_top);
            }
            (None, Some(buttons_top)) => header.place(NotesSidebarHeaderPlace {
                content: place.content,
                shown: place.shown,
                buttons_top,
            }),
            (None, None) => header.hide(),
        }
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
    /// Whether the host has given its first state.
    pub started: bool,
    /// The host's primary pointer, whose rows are swiped when it is a finger.
    pub primary_pointer: host_contract::PointerKind,
    /// The menu open on a row.
    pub row_menu: Option<NoteRowMenu>,
    /// The menu open in the notes sidebar.
    pub notes_sidebar_menu: Option<NotesSidebarMenu>,
    /// The dialog open over the notes sidebar.
    pub notes_sidebar_dialog: Option<NotesSidebarDialog>,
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
