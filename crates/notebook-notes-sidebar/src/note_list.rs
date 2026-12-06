use crate::theme::{NOTE_LIST_HEADER_BAND, NOTE_LIST_ROOM_ABOVE_ROWS, NOTE_LIST_ROOM_BELOW_ROWS};
use drawing::Colour;
use geometry::{Point, Rect, Size};
use host_contract::{HostTime, KeyConventions, PointerKind, ScrollerName};
use interface_kit::{
    ListRooms, ListRow, ListRowLines, Picture, RowAction, RowActionShows, RowGlide, RowReveal,
    RowSwipeAction, Theme,
};
use notebook_editor::Action;
use notebook_model::{NoteId, NoteOrder, NotebookId, Time};

use text_layout::Fonts;

mod empty_words;
mod views;

pub use views::{NoteListLook, NoteListOver, NoteListProps, note_list};

use crate::note_list_rows::NoteListRows;
use crate::notebook_switcher::NOTEBOOK_SWITCHER_BAND;
use crate::row_date::row_date_in_order;
use crate::row_pictures::{ARROW_TURNING_BACK, CROSS, TRASH};
use crate::search_field::search_band;
use crate::sidebar_words::SidebarWords;

const BLANK_NOTE_ROW: &str = "New Note";
const NO_NOTES: &str = "No Notes";
const NO_DELETED_NOTES: &str = "No Recently Deleted Notes";
const NO_MATCHES: &str = "No Matches";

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
    /// Beside the notebook view: the header and the search field above the list, the notebook switcher below it.
    Beside,
    /// On a phone's strip, as the Swift app laid it out: the list runs the sidebar's whole height, short of the
    /// hairline's gutter on its trailing side, and its rows scroll under the notebook's title at the top and the search
    /// field and New Note at the foot, which keep the room given clear above its first row and below its last.
    Strip {
        /// The room above the first row, from the sidebar's top.
        above: f32,
        /// The room below the last row, from the sidebar's foot.
        below: f32,
    },
}

/// The gutter a phone's strip keeps between the note list and the notes sidebar's trailing edge: as far in as the
/// strip's hairline, so that the marked row's border lies over the hairline as one line.
#[must_use]
pub fn strip_trailing_gutter(theme: &Theme) -> f32 {
    f32::from(theme.sizes.strip_hairline_in_from_the_right)
}

/// One row of the note list, as its views show it: the row, and its lines laid out at the row's width.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteRow {
    /// The row.
    pub row: ListRow,
    /// Its lines.
    pub lines: ListRowLines,
    width: f32,
}

/// A press the note list's views sent: on a row, by its key, on one of its actions, a finger's swipe of it, or a
/// secondary press asking for its menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteRowPress {
    /// A press on the row.
    Row(u64),
    /// A press on the row's action at `action`, counted from its leading side.
    Action {
        /// The row's key.
        row: u64,
        /// The action's place among the row's actions.
        action: usize,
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
        /// The note.
        note: NoteId,
        /// Where the menu opens.
        at: geometry::Point,
    },
}

/// The list of the current notebook's notes in the notes sidebar, above the notebook switcher, as its views show it.
///
/// It has a row for each note, earliest first, with its note preview, or "New Note" for a blank note, over the day
/// it was created. The row of the note being read is marked and revealed, and an empty notebook says "No Notes" with
/// a hint in place of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteList {
    theme: Theme,
    hint: &'static str,
    place: Option<NoteListPlace>,
    count: usize,
    shows_deleted: bool,
    searched: bool,
    empty_lines: Option<(SidebarWords, SidebarWords)>,
    no_deleted_notes: Option<SidebarWords>,
    no_matches: Option<SidebarWords>,
    rows: Vec<NoteRow>,
    marked: Option<u64>,
    revealed: Option<RowReveal>,
    glided: Option<RowGlide>,
}

impl NoteList {
    /// A note list in `theme`, whose empty notebook's hint names the key for a new note under `key_conventions`
    /// when the primary pointer is a mouse, and New Note's plus when it is a finger, as the Swift app's iPhone did.
    #[must_use]
    pub const fn new(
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
            count: 0,
            shows_deleted: false,
            searched: false,
            empty_lines: None,
            no_deleted_notes: None,
            no_matches: None,
            rows: Vec::new(),
            marked: None,
            revealed: None,
            glided: None,
        }
    }

    /// Where the search field goes: the top of the room below the notes sidebar's header, for `content`.
    #[must_use]
    pub const fn search_field_top(content: Rect) -> f32 {
        content.origin.y + NOTE_LIST_HEADER_BAND
    }

    /// Puts it in the notes sidebar where `place` says, below the search field, with a row for each of `note_count`
    /// notes.
    pub const fn place(&mut self, place: NoteListPlace, note_count: usize) {
        self.place = Some(place);
        self.count = note_count;
    }

    /// It stops showing, as the sidebar closes.
    pub const fn hide(&mut self) {
        self.place = None;
    }

    fn region_and_rooms(&self) -> Option<(Rect, ListRooms)> {
        let place = self.place?;
        let content = place.content;
        Some(match place.bands {
            NoteListBands::Beside => {
                let above = NOTE_LIST_HEADER_BAND + search_band(&self.theme);
                let region = Rect::new(
                    Point::new(content.origin.x, content.origin.y + above),
                    Size::new(
                        content.size.width,
                        (content.size.height - above - NOTEBOOK_SWITCHER_BAND).max(0.0),
                    ),
                );
                (
                    region,
                    ListRooms {
                        above: NOTE_LIST_ROOM_ABOVE_ROWS,
                        below: NOTE_LIST_ROOM_BELOW_ROWS,
                    },
                )
            }
            NoteListBands::Strip { above, below } => (
                Rect::new(
                    content.origin,
                    Size::new(
                        (content.size.width - strip_trailing_gutter(&self.theme)).max(0.0),
                        content.size.height,
                    ),
                ),
                ListRooms { above, below },
            ),
        })
    }

    /// Gives the list its rows, one for each of `rows`, with the dates of `note_order` as they read at `now`, or for a
    /// search hit the words around its match, and lays out what an empty list says. A row of the notebook's notes has
    /// an action that deletes its note, shown under the mouse; a row of Recently Deleted has Restore and Delete
    /// Permanently.
    pub fn give_rows(
        &mut self,
        (rows, note_order): (NoteListRows<'_>, NoteOrder),
        now: Time,
        fonts: &mut Fonts,
    ) {
        if self.shows_deleted != rows.are_deleted() {
            self.shows_deleted = rows.are_deleted();
            self.marked = None;
        }
        self.searched = matches!(rows, NoteListRows::Searched { .. });
        let actions = row_actions(rows.are_deleted());
        let swipe = (!rows.are_deleted()).then(|| RowSwipeAction {
            label: DELETE_NOTE.to_owned(),
            picture: TRASH,
        });
        let row_width = self.region_and_rooms().map_or(0.0, |(region, _)| {
            f32::from(self.theme.sizes.list_side_inset).mul_add(-2.0, region.size.width)
        });
        let theme = self.theme;
        let mut laid_out: std::collections::HashMap<u64, NoteRow> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(|row| (row.row.key, row))
            .collect();
        self.rows = (0..rows.len())
            .filter_map(|row| {
                let note = rows.summary(row)?;
                let second_line = rows
                    .snippet(row)
                    .map_or_else(|| row_date_in_order(note, note_order, now), str::to_owned);
                let row = ListRow {
                    key: row_key(note.id),
                    first_line: note
                        .preview
                        .clone()
                        .unwrap_or_else(|| BLANK_NOTE_ROW.to_owned()),
                    second_line: Some(second_line),
                    actions: actions.clone(),
                    swipe: swipe.clone(),
                };
                Some(match laid_out.remove(&row.key) {
                    Some(kept) if kept.row == row && kept.width.total_cmp(&row_width).is_eq() => {
                        kept
                    }
                    _ => NoteRow {
                        lines: ListRowLines::lay_out(&row, row_width, fonts, &theme),
                        row,
                        width: row_width,
                    },
                })
            })
            .collect();
        self.lay_out_words(fonts);
    }

    /// Marks the row of the note being read, `note` among the notes in order, and reveals it when it changed. Among
    /// `rows` while searched, the row is the note's hit, and none when the search did not find it; in Recently
    /// Deleted none is. Says whether the marked row changed.
    pub fn follow_note_read(&mut self, note: Option<usize>, rows: NoteListRows<'_>) -> bool {
        let marked = note
            .and_then(|note| rows.row_of_note(note))
            .and_then(|row| self.rows.get(row))
            .map(|row| row.row.key);
        if marked == self.marked {
            return false;
        }
        self.marked = marked;
        if let Some(key) = marked {
            self.revealed = Some(RowReveal {
                key,
                asked: self.revealed.map_or(1, |revealed| revealed.asked + 1),
            });
        }
        true
    }

    /// Names the action a press on a row of the notebook's notes makes, going to its note or opening its search hit,
    /// or what a row's action, its swipe or its menu asks, among `rows`, the rows it was given.
    #[must_use]
    pub fn answer(&self, press: NoteRowPress, rows: NoteListRows<'_>) -> NoteListAnswer {
        let key = match press {
            NoteRowPress::Row(row)
            | NoteRowPress::Swiped(row)
            | NoteRowPress::Action { row, .. }
            | NoteRowPress::Menu { row, .. } => row,
        };
        let mut answer = NoteListAnswer::default();
        let Some(row) = self.rows.iter().position(|row| row.row.key == key) else {
            return answer;
        };
        let Some(note) = rows.summary(row).map(|summary| summary.id) else {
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
            NoteRowPress::Row(_) => {}
            NoteRowPress::Action { action: 0, .. } if rows.are_deleted() => {
                answer.ask = Some(NoteListAsk::Restore(note));
            }
            NoteRowPress::Action { .. } if rows.are_deleted() => {
                answer.ask = Some(NoteListAsk::DeletePermanently(note));
            }
            NoteRowPress::Action { .. } | NoteRowPress::Swiped(_) => {
                answer.ask = Some(NoteListAsk::Delete(note));
            }
            NoteRowPress::Menu { at, .. } => {
                answer.ask = Some(NoteListAsk::Menu { note, at });
            }
        }
        answer
    }

    /// Its rows, for its views.
    #[must_use]
    pub fn rows(&self) -> &[NoteRow] {
        &self.rows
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

    /// How it shows, on the sidebar's `paper`, while its rows can be swiped as `swipes` says, with `over_list` drawn
    /// over it, such as the search field, for its views.
    #[must_use]
    pub fn look(&self, paper: Colour, swipes: bool, over: NoteListOver) -> NoteListLook {
        let Some(((region, rooms), place)) = self.region_and_rooms().zip(self.place) else {
            return NoteListLook::hidden(&self.theme, over);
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
            paper,
            swipes,
            empty_words: self
                .words_and_places()
                .into_iter()
                .map(|(words, rect)| (words.clone(), from_shown(rect)))
                .collect(),
            over_list: over.drawn,
            search_field: over.search_field,
        }
    }
}

fn row_actions(deleted: bool) -> Vec<RowAction> {
    if deleted {
        vec![
            row_action(
                "note list restore",
                RESTORE,
                ARROW_TURNING_BACK,
                RowActionShows::Always,
            ),
            RowAction {
                destructive: true,
                ..row_action(
                    "note list delete permanently",
                    DELETE_PERMANENTLY,
                    TRASH,
                    RowActionShows::Always,
                )
            },
        ]
    } else {
        vec![row_action(
            "note list delete",
            DELETE_NOTE,
            CROSS,
            RowActionShows::OnHover,
        )]
    }
}

fn row_action(
    control: &'static str,
    label: &str,
    picture: Picture,
    shows: RowActionShows,
) -> RowAction {
    RowAction {
        control,
        label: label.to_owned(),
        picture,
        shows,
        destructive: false,
    }
}

fn row_key(note: NoteId) -> u64 {
    let hash = note
        .id()
        .to_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    hash.max(1)
}
