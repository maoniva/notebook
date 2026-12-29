use crate::theme::{NOTE_LIST_HEADER_BAND, NOTE_LIST_ROOM_ABOVE_ROWS};
use geometry::{Point, Rect, Size};
use host_contract::{HostTime, KeyConventions, PointerKind, ScrollerName};
use interface_kit::{ListRooms, RevealPace, RowGlide, RowReveal, Theme};
use notebook_editor::Action;
use notebook_model::{NoteId, NoteOrder, NotebookId, Time, TimeZone};
use std::sync::atomic::Ordering;

use text_layout::Fonts;

mod empty_words;
mod heading;
mod note_row;
mod row_lists;
mod rows_given;
mod views;

pub use note_row::NoteRow;
pub use note_row::row_key;
use note_row::{LOOK_REVISIONS, ROWS_REVISIONS};
use rows_given::RowsGiven;

pub use views::{NoteListLook, NoteListProps, note_list};

use crate::header::strip_room_above_rows;
use crate::note_list_rows::NoteListRows;
use crate::sidebar_words::SidebarWords;

const NO_NOTES: &str = "No Notes";
const NO_DELETED_NOTES: &str = "No Recently Deleted Notes";
const NO_MATCHES: &str = "No Matches";

/// What the note list filter menu calls the deleted notes, and the note list's heading while it shows them.
pub const RECENTLY_DELETED: &str = "Recently Deleted";
const DELETE_NOTE: &str = "Delete Note";
const RESTORE: &str = "Restore";
const DELETE_PERMANENTLY: &str = "Delete Permanently";

/// The scroller the note list scrolls on.
pub const NOTE_LIST_SCROLLER: ScrollerName = ScrollerName("note list");

/// Where the notes sidebar lies: where its content is laid out, at its whole width, the part that shows, and what
/// lies above and below the note list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteListPlace {
    /// Where the sidebar's content is laid out.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// What lies above and below the note list.
    pub bands: NoteListBands,
}

/// What lies above and below the note list in the notes sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteListBands {
    /// Beside the notebook view: the list starts under the header and runs to the sidebar's foot, where its rows
    /// scroll under the controls, which keep the room given clear below its last row.
    Beside {
        /// The room below the last row, from the sidebar's foot.
        below: f32,
    },
    /// On a phone's strip: the list fills the sidebar, and its rows scroll under the header's button at the top and
    /// the controls at the foot, which keep the room given clear above its first row and below its last.
    Strip {
        /// The room above the first row, from the sidebar's top.
        above: f32,
        /// The room below the last row, from the sidebar's foot.
        below: f32,
    },
}

/// An action of a row of Recently Deleted, the only rows of the note list that have any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteRowAction {
    /// Restore.
    Restore,
    /// Delete Permanently.
    DeletePermanently,
}

impl NoteListBands {
    /// On a phone's strip, below the `strip_covered_top` the platform covers there, or beside the notebook view with
    /// none, with the room `below` clear under the last row.
    #[must_use]
    pub fn on_strip_or_beside(strip_covered_top: Option<f32>, below: f32) -> Self {
        strip_covered_top.map_or(Self::Beside { below }, |covered_top| Self::Strip {
            above: strip_room_above_rows(covered_top),
            below,
        })
    }
}

/// A press the note list's views sent: on a row, by its key, on one of its actions, a finger's swipe of it, or a
/// secondary press asking for its menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteRowPress {
    /// A press on the row.
    Row(u64),
    /// A press on one of the actions of a row of Recently Deleted.
    Action {
        /// The row's key.
        row: u64,
        /// Which action.
        action: NoteRowAction,
    },
    /// A swipe of the row past its threshold.
    Swiped(u64),
    /// A secondary press on the row at a point of the app area.
    Menu {
        /// The row's key.
        row: u64,
        /// Where the press was.
        at: Point,
    },
}

/// What a press on the note list asks: an action, such as going to a note, or something its user decides on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteListAnswer {
    /// The action the press names.
    pub action: Option<Action>,
    /// What it asks of the note list's user.
    pub ask: Option<NoteListAsk>,
}

/// What a row's action or menu asks of the note list's user, which decides whether to ask the person first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteListAsk {
    /// Move the note to Recently Deleted.
    Delete(NoteId),
    /// Bring the note back from Recently Deleted.
    Restore(NoteId),
    /// Delete the note in Recently Deleted for good.
    DeletePermanently(NoteId),
    /// Move the note to another notebook.
    Move {
        /// The note.
        note: NoteId,
        /// The notebook it goes to.
        to: NotebookId,
    },
    /// Make a note like it in another notebook.
    Copy {
        /// The note.
        note: NoteId,
        /// The notebook the copy goes to.
        to: NotebookId,
    },
    /// Make a note like it in this notebook, and go to it.
    Duplicate(NoteId),
    /// Open the menu of the note's row at a point of the app area.
    Menu {
        /// The key of the row it opens on.
        row: u64,
        /// The note.
        note: NoteId,
        /// Where the menu opens.
        at: geometry::Point,
    },
}

/// The list of the current notebook's notes in the notes sidebar, under the notes sidebar controls, as its views show
/// it.
///
/// It has a row for each note, earliest first, with its note preview, or "New Note" for a blank note, over the day
/// it was created. The row of the note being read is marked and revealed, and an empty notebook says "No Notes" with
/// a hint in place of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteList {
    theme: Theme,
    hint: &'static str,
    place: Option<NoteListPlace>,
    heading: Option<heading::NoteListHeading>,
    count: usize,
    shows_deleted: bool,
    searched: bool,
    empty_lines: Option<(SidebarWords, SidebarWords)>,
    no_deleted_notes: Option<SidebarWords>,
    no_matches: Option<SidebarWords>,
    rows: Vec<NoteRow>,
    rows_given: RowsGiven,
    rows_revision: u64,
    look_revision: u64,
    marked: Option<u64>,
    revealed: Option<RowReveal>,
    glided: Option<RowGlide>,
}

impl NoteList {
    /// A note list in `theme`, whose empty notebook's hint names the key for a new note under `key_conventions`
    /// when the primary pointer is a mouse, and New Note's plus when it is a finger, as the Swift app's iPhone did.
    #[must_use]
    pub fn new(
        theme: Theme,
        key_conventions: KeyConventions,
        primary_pointer: PointerKind,
    ) -> Self {
        Self {
            theme,
            hint: match (primary_pointer, key_conventions) {
                (PointerKind::Finger, _) => "Swipe right and tap + to create one",
                (_, KeyConventions::CommandKey) => "Press ⌘N to create one",
                (_, KeyConventions::ControlKey) => "Press Ctrl+N to create one",
            },
            place: None,
            heading: None,
            count: 0,
            shows_deleted: false,
            searched: false,
            empty_lines: None,
            no_deleted_notes: None,
            no_matches: None,
            rows: Vec::new(),
            rows_given: RowsGiven::default(),
            rows_revision: 0,
            look_revision: LOOK_REVISIONS.fetch_add(1, Ordering::Relaxed),
            marked: None,
            revealed: None,
            glided: None,
        }
    }

    /// Draws it in `theme` from now on, laid out as before: a theme of another appearance, with the same sizes.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.look_changed();
        }
    }

    /// Puts it in the notes sidebar where `place` says, with a row for each of `note_count`
    /// notes.
    pub fn place(&mut self, place: NoteListPlace, note_count: usize) {
        if self.place != Some(place) || self.count != note_count {
            self.place = Some(place);
            self.count = note_count;
            self.look_changed();
        }
    }

    /// It stops showing, as the sidebar closes.
    pub fn hide(&mut self) {
        if self.place.take().is_some() {
            self.look_changed();
        }
    }

    pub(super) fn look_changed(&mut self) {
        self.look_revision = LOOK_REVISIONS.fetch_add(1, Ordering::Relaxed);
    }

    fn region_and_rooms(&self) -> Option<(Rect, ListRooms)> {
        let place = self.place?;
        let content = place.content;
        Some(match place.bands {
            NoteListBands::Beside { below } => (
                Rect::new(
                    Point::new(content.origin.x, content.origin.y + NOTE_LIST_HEADER_BAND),
                    Size::new(
                        content.size.width,
                        (content.size.height - NOTE_LIST_HEADER_BAND).max(0.0),
                    ),
                ),
                ListRooms {
                    above: NOTE_LIST_ROOM_ABOVE_ROWS,
                    below,
                },
            ),
            NoteListBands::Strip { above, below } => (content, ListRooms { above, below }),
        })
    }

    /// Gives the list its rows, one for each of `rows`, with the dates of `note_order` as they read at `now` in
    /// `time_zone`, and lays out what an empty list says. A row of the notebook's notes has no action, since its menu
    /// deletes its note; a row of Recently Deleted has Restore and Delete Permanently. While it is searched it keeps no
    /// rows: its views draw the notes found from the search's worker value.
    pub fn give_rows(
        &mut self,
        (rows, note_order): (NoteListRows<'_>, NoteOrder),
        now: Time,
        time_zone: &TimeZone,
        fonts: &mut Fonts,
    ) {
        if self.shows_deleted != rows.are_deleted() {
            self.shows_deleted = rows.are_deleted();
            self.marked = None;
            self.look_changed();
        }
        if self.searched != rows.is_searched() {
            self.searched = rows.is_searched();
            self.look_changed();
        }
        if self.searched {
            if !self.rows.is_empty() {
                self.rows.clear();
                self.rows_given.forget();
                self.rows_revision = ROWS_REVISIONS.fetch_add(1, Ordering::Relaxed);
            }
            self.lay_out_words(fonts);
            return;
        }
        self.work_out_rows(rows, note_order, now, time_zone);
        self.lay_out_words(fonts);
    }

    /// Marks the row of the note being read, `note` among the notes in order, and reveals it when it changed. Among
    /// `rows` while searched, the row is the note's hit, and none when the search did not find it; in Recently
    /// Deleted none is. Says whether the marked row changed.
    pub fn follow_note_read(&mut self, note: Option<usize>, rows: NoteListRows<'_>) -> bool {
        let marked = note.and_then(|note| match rows {
            NoteListRows::Notes(_) => self.rows.get(note).map(|row| row.row.key),
            NoteListRows::Deleted(_) => None,
            NoteListRows::Searched { notes, .. } => {
                let id = notes.get(note)?.id;
                rows.found_shown()
                    .any(|found| found.note == id)
                    .then(|| row_key(id))
            }
        });
        if marked == self.marked {
            return false;
        }
        self.marked = marked;
        self.reveal_marked_row(RevealPace::Eased);
        true
    }

    /// Asks its views to reveal the marked row, if there is one, wherever the list is scrolled to.
    pub fn reveal_marked_row(&mut self, pace: RevealPace) {
        if let Some(key) = self.marked {
            self.revealed = Some(RowReveal {
                key,
                asked: self.revealed.map_or(1, |revealed| revealed.asked + 1),
                pace,
            });
        }
    }

    /// Names the action a press on a row of the notebook's notes makes, going to its note or opening its search hit,
    /// or what a row's action, its swipe or its menu asks, among `rows`, the notes there are now, which may have moved
    /// since its rows were given.
    #[must_use]
    pub fn answer(press: NoteRowPress, rows: NoteListRows<'_>) -> NoteListAnswer {
        let key = match press {
            NoteRowPress::Row(row)
            | NoteRowPress::Swiped(row)
            | NoteRowPress::Action { row, .. }
            | NoteRowPress::Menu { row, .. } => row,
        };
        let mut answer = NoteListAnswer::default();
        let Some((row, note)) = rows.row_with_key(key) else {
            return answer;
        };
        match press {
            NoteRowPress::Row(_) if !rows.are_deleted() => {
                answer.action = Some(
                    rows.search_hit_place(row)
                        .map_or(Action::GoToNote(note), |found| {
                            Action::OpenSearchHit(found.clone())
                        }),
                );
            }
            NoteRowPress::Action { action, .. } if rows.are_deleted() => {
                answer.ask = Some(match action {
                    NoteRowAction::Restore => NoteListAsk::Restore(note),
                    NoteRowAction::DeletePermanently => NoteListAsk::DeletePermanently(note),
                });
            }
            NoteRowPress::Row(_) | NoteRowPress::Action { .. } => {}
            NoteRowPress::Swiped(_) => {
                answer.ask = Some(NoteListAsk::Delete(note));
            }
            NoteRowPress::Menu { at, .. } => {
                answer.ask = Some(NoteListAsk::Menu { row: key, note, at });
            }
        }
        answer
    }

    /// Whether it shows the notes a search found in place of the notebook's notes.
    #[must_use]
    pub const fn is_searched(&self) -> bool {
        self.searched
    }

    /// Its rows, for its views.
    #[must_use]
    pub fn rows(&self) -> &[NoteRow] {
        &self.rows
    }

    /// A number that changes each time its rows do, and that no other note list's rows have had, so its user gives its
    /// views the rows only when they changed. It is 0 while it has no rows yet.
    #[must_use]
    pub const fn rows_revision(&self) -> u64 {
        self.rows_revision
    }

    /// How many times it has worked out a row.
    #[must_use]
    pub const fn rows_worked_out(&self) -> u64 {
        self.rows_given.worked_out()
    }

    /// A number that changes each time what [`Self::look`] gives from it does, and that no other note list has had, so
    /// its user works out its look again only then.
    #[must_use]
    pub const fn look_revision(&self) -> u64 {
        self.look_revision
    }

    /// The key of the marked row, for its views.
    #[must_use]
    pub const fn marked(&self) -> Option<u64> {
        self.marked
    }

    /// The row it last asked its views to reveal.
    #[must_use]
    pub const fn revealed(&self) -> Option<RowReveal> {
        self.revealed
    }

    /// Glides the row of `note` into its place from `time`, as a row just added to the list.
    pub fn glide_in(&mut self, note: NoteId, time: HostTime) {
        self.glided = Some(RowGlide {
            key: row_key(note),
            started: time,
        });
    }

    /// The row its views glide into its place.
    #[must_use]
    pub const fn glided(&self) -> Option<RowGlide> {
        self.glided
    }

    /// How it shows, while its rows can be swiped as `swipes` says, and the notes found that are
    /// `found_gone` from the notebook left out of its rows found, for its views.
    #[must_use]
    pub fn look(&self, swipes: bool, found_gone: Vec<NoteId>) -> NoteListLook {
        let Some(((region, rooms), place)) = self.region_and_rooms().zip(self.place) else {
            return NoteListLook::hidden(&self.theme);
        };
        let shown = place.shown;
        let from_shown = |rect: Rect| {
            Rect::new(
                Point::new(
                    rect.origin.x - shown.origin.x,
                    rect.origin.y - shown.origin.y,
                ),
                rect.size,
            )
        };
        NoteListLook {
            shown,
            region: Some(from_shown(region)),
            rooms,
            theme: self.theme,
            swipes,
            heading: self.heading_and_place(),
            empty_words: self
                .words_and_places()
                .into_iter()
                .map(|(words, rect)| (words.clone(), from_shown(rect)))
                .collect(),
            searched: self.searched,
            found_gone,
            row_menu: None,
            menu: None,
            dialog: None,
        }
    }
}
