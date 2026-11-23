use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostEvent, HostRequest, HostTime, KeyConventions, ScrollerName};
use interface_kit::{
    ControlDescriptions, ControlId, List, ListActivation, ListPlace, ListRow, Picture, RowAction,
    RowActionShows, Theme,
};
use notebook_editor::Action;
use notebook_model::{NoteId, NoteOrder, Time};
use notebook_store::{DeletedNote, NoteSummary};
use text_layout::{Fonts, TextColours};

use crate::notebook_switcher::NOTEBOOK_SWITCHER_BAND;
use crate::row_date::row_date_in_order;
use crate::row_pictures::{ARROW_TURNING_BACK, CROSS, TRASH};
use crate::search_field::search_band;
use crate::sidebar_words::SidebarWords;

const HEADER_BAND: f32 = 42.0;
const ROOM_ABOVE_ROWS: f32 = 4.0;
const ROOM_BELOW_ROWS: f32 = 8.0;
const BLANK_NOTE_ROW: &str = "New Note";
const NO_NOTES: &str = "No Notes";
const NO_DELETED_NOTES: &str = "No Recently Deleted Notes";

const DELETE_NOTE: &str = "Delete Note";
const RESTORE: &str = "Restore";
const DELETE_PERMANENTLY: &str = "Delete Permanently";

/// The scroller the note list scrolls on.
pub const NOTE_LIST_SCROLLER: ScrollerName = ScrollerName("note list");

/// Where the notes sidebar lies: where its content is laid out, at its whole width, and the part that shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteListPlace {
    /// Where the sidebar's content is laid out.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
}

/// What the note list did with an event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteListResponse {
    /// The event was the note list's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The action the event names, such as going to a note.
    pub action: Option<Action>,
    /// What a press on a row's action or a secondary press on a row asks of the note list's user.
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
    /// Open the menu of the note's row at a point of the app area.
    Menu {
        /// The note.
        note: NoteId,
        /// Where the menu opens.
        at: geometry::Point,
    },
}

/// One row of the note list while it is searched: a note that holds the words, with what its row shows under its note
/// preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchRow {
    /// Where the note is among the notebook's notes in order.
    pub note: usize,
    /// The words of the note around the match.
    pub snippet: String,
}

/// The notes the note list has a row for.
///
/// They are the notebook's, in the note order, its notes in Recently Deleted, the one deleted longest ago first, or
/// the search hits among the notebook's notes, in the note order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteListRows<'a> {
    /// The notebook's notes.
    Notes(&'a [NoteSummary]),
    /// Its notes in Recently Deleted.
    Deleted(&'a [DeletedNote]),
    /// The search hits among `notes`, the notebook's notes, each over the words around its match.
    Searched {
        /// The notebook's notes in order.
        notes: &'a [NoteSummary],
        /// The rows, in the notes' order.
        rows: &'a [SearchRow],
    },
}

impl NoteListRows<'_> {
    /// How many rows there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.len(),
            Self::Deleted(deleted) => deleted.len(),
            Self::Searched { rows, .. } => rows.len(),
        }
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn summary(&self, row: usize) -> Option<&NoteSummary> {
        match self {
            Self::Notes(notes) => notes.get(row),
            Self::Deleted(deleted) => deleted.get(row).map(|deleted| &deleted.summary),
            Self::Searched { notes, rows } => notes.get(rows.get(row)?.note),
        }
    }

    fn snippet(&self, row: usize) -> Option<&str> {
        match self {
            Self::Searched { rows, .. } => rows.get(row).map(|row| row.snippet.as_str()),
            Self::Notes(_) | Self::Deleted(_) => None,
        }
    }

    fn row_of_note(&self, note: usize) -> Option<usize> {
        match self {
            Self::Notes(_) => Some(note),
            Self::Deleted(_) => None,
            Self::Searched { rows, .. } => rows.iter().position(|row| row.note == note),
        }
    }

    const fn are_deleted(&self) -> bool {
        matches!(self, Self::Deleted(_))
    }
}

/// The list of the current notebook's notes in the notes sidebar, above the notebook switcher.
///
/// It has a row for each note, earliest first, with its note preview, or "New Note" for a blank note, over the day
/// it was created. The row of the note being read is marked and revealed, and an empty notebook says "No Notes" with
/// a hint in place of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteList {
    list: List,
    theme: Theme,
    hint: &'static str,
    place: Option<NoteListPlace>,
    count: usize,
    shows_deleted: bool,
    searched: bool,
    empty_lines: Option<(SidebarWords, SidebarWords)>,
    no_deleted_notes: Option<SidebarWords>,
}

impl NoteList {
    /// A note list in `theme`, whose empty notebook's hint names the key for a new note under `key_conventions`.
    #[must_use]
    pub fn new(theme: Theme, key_conventions: KeyConventions) -> Self {
        Self {
            list: List::new(
                ControlId::new("note list", 0),
                "Note List",
                NOTE_LIST_SCROLLER,
                theme,
            ),
            theme,
            hint: match key_conventions {
                KeyConventions::CommandKey => "Press ⌘N to create one",
                KeyConventions::ControlKey => "Press Ctrl+N to create one",
            },
            place: None,
            count: 0,
            shows_deleted: false,
            searched: false,
            empty_lines: None,
            no_deleted_notes: None,
        }
    }

    /// Where the search field goes: the top of the room below the notes sidebar's header, for `content`.
    #[must_use]
    pub const fn search_field_top(content: Rect) -> f32 {
        content.origin.y + HEADER_BAND
    }

    /// Puts it in the notes sidebar where `place` says, below the search field, with a row for each of `note_count`
    /// notes.
    pub fn place(&mut self, place: NoteListPlace, note_count: usize) {
        self.place = Some(place);
        self.count = note_count;
        let content = place.content;
        let above = HEADER_BAND + search_band(&self.theme);
        let region = Rect::new(
            Point::new(content.origin.x, content.origin.y + above),
            Size::new(
                content.size.width,
                (content.size.height - above - NOTEBOOK_SWITCHER_BAND).max(0.0),
            ),
        );
        self.list.place(ListPlace {
            region,
            shown: place.shown,
            row_count: note_count,
            room_above: ROOM_ABOVE_ROWS,
            room_below: ROOM_BELOW_ROWS,
        });
    }

    /// It stops showing and taking input, and its scroller is removed, as the sidebar closes.
    pub fn hide(&mut self) {
        self.place = None;
        self.list.hide();
    }

    /// Gives the list the rows that show of `rows`, with the dates of `note_order` as they read at `now`, or for a
    /// search hit the words around its match, and lays out what an empty list says. A row of the notebook's notes has
    /// an action that deletes its note, shown under the mouse; a row of Recently Deleted has Restore and Delete
    /// Permanently.
    pub fn give_rows(
        &mut self,
        (rows, note_order): (NoteListRows<'_>, NoteOrder),
        now: Time,
        fonts: &mut Fonts,
    ) {
        let wanted = self.list.rows_wanted();
        if self.shows_deleted != rows.are_deleted() {
            self.shows_deleted = rows.are_deleted();
            self.list.mark(None);
        }
        self.searched = matches!(rows, NoteListRows::Searched { .. });
        let actions = if rows.are_deleted() {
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
        };
        let list_rows = wanted
            .clone()
            .filter_map(|row| {
                let note = rows.summary(row)?;
                let second_line = rows
                    .snippet(row)
                    .map_or_else(|| row_date_in_order(note, note_order, now), str::to_owned);
                Some(ListRow {
                    key: row_key(note.id),
                    first_line: note
                        .preview
                        .clone()
                        .unwrap_or_else(|| BLANK_NOTE_ROW.to_owned()),
                    second_line: Some(second_line),
                    actions: actions.clone(),
                })
            })
            .collect();
        self.list.set_rows(wanted.start, list_rows, fonts);
        self.lay_out_words(fonts);
    }

    /// Marks the row of the note being read, `note` among the notes in order, and reveals it when it changed: over
    /// a short ease, or at once when no row was marked before, as when the sidebar opens. Among `rows` while
    /// searched, the row is the note's hit, and none when the search did not find it; in Recently Deleted none is.
    pub fn follow_note_read(
        &mut self,
        (note, rows): (Option<usize>, NoteListRows<'_>),
        time: HostTime,
    ) -> bool {
        let note = note.and_then(|note| rows.row_of_note(note));
        let marked_before = self.list.marked();
        let changed = self.list.mark(note);
        match note.filter(|_| changed) {
            Some(note) if marked_before.is_some() => self.list.reveal(note, time),
            Some(note) => self.list.reveal_at_once(note),
            None => {}
        }
        changed
    }

    /// Glides the row of the note at `note`, among the notes in order, into its place, as a note just added does.
    pub const fn glide_in(&mut self, note: usize, time: HostTime) {
        self.list.glide_in(note, time);
    }

    /// Takes the events that are its own, and names the action a press on a row of the notebook's notes makes,
    /// going to its note, or what a row's action or its menu asks, among `rows`, the rows it was given.
    pub fn handle_event(&mut self, event: &HostEvent, rows: NoteListRows<'_>) -> NoteListResponse {
        let response = self.list.handle_event(event);
        let mut answer = NoteListResponse {
            taken: response.taken,
            redraw: response.redraw,
            ..NoteListResponse::default()
        };
        let Some(activated) = response.activated else {
            return answer;
        };
        let row = match activated {
            ListActivation::Row(row)
            | ListActivation::Action { row, .. }
            | ListActivation::MenuWanted { row, .. } => row,
        };
        let Some(note) = rows.summary(row).map(|summary| summary.id) else {
            return answer;
        };
        match activated {
            ListActivation::Row(_) if !rows.are_deleted() => {
                answer.action = Some(Action::GoToNote(note));
            }
            ListActivation::Row(_) => {}
            ListActivation::Action { action: 0, .. } if rows.are_deleted() => {
                answer.ask = Some(NoteListAsk::Restore(note));
            }
            ListActivation::Action { .. } if rows.are_deleted() => {
                answer.ask = Some(NoteListAsk::DeletePermanently(note));
            }
            ListActivation::Action { .. } => answer.ask = Some(NoteListAsk::Delete(note)),
            ListActivation::MenuWanted { at, .. } => {
                answer.ask = Some(NoteListAsk::Menu { note, at });
            }
        }
        answer
    }

    /// Says whether it has the keyboard's focus, so that it takes the keys that move among its rows, and whether that
    /// changed.
    pub const fn set_focused(&mut self, focused: bool) -> bool {
        self.list.set_focused(focused)
    }

    /// Moves a reveal on to `time`, the time of the frame about to be drawn.
    pub fn advance(&mut self, time: HostTime) {
        self.list.advance(time);
    }

    /// Whether nothing of its own moves at `time`.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        self.list.is_still(time)
    }

    /// When its scroll view's own momentum next wants a wake.
    #[must_use]
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.list.wake_at()
    }

    /// What it asks of the host: its scroller, and a frame while it reveals a row.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.list.drain_requests(requests);
    }

    /// The note list's scrolled place, for a script to read.
    #[must_use]
    pub const fn offset(&self) -> f64 {
        self.list.offset()
    }

    /// Adds it to a display list over the sidebar's `paper`: its rows, or what an empty notebook
    /// says, clipped to what shows of the sidebar.
    pub fn draw(&self, paper: Colour, display_list: &mut DisplayList) {
        let Some(place) = self.place else {
            return;
        };
        self.list.draw(paper, display_list);
        let mut words = DisplayList::new();
        let secondary = TextColours {
            ink: self.theme.secondary_ink,
            highlight: self.theme.label_highlight,
        };
        if let Some(no_deleted_notes) = self.no_deleted_notes_shown() {
            let (no_deleted_notes_at, _) = self.empty_places(no_deleted_notes, no_deleted_notes);
            no_deleted_notes.draw(no_deleted_notes_at.origin, secondary, &mut words);
        } else if let Some((no_notes, hint)) = self.no_notes_shown() {
            let (no_notes_at, hint_at) = self.empty_places(no_notes, hint);
            no_notes.draw(no_notes_at.origin, secondary, &mut words);
            hint.draw(hint_at.origin, secondary, &mut words);
        }
        display_list.push(drawing::DisplayItem::Clip {
            rect: place.shown,
            corner_radius: 0.0,
            items: words,
        });
    }

    /// Adds the list and its rows inside `parent`, the notes sidebar, then what an empty
    /// notebook says, as text.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        let Some(place) = self.place else {
            return;
        };
        self.list.describe(Some(parent), descriptions);
        let shown = |rect: Rect| {
            rect.overlap(place.shown)
                .unwrap_or_else(|| Rect::new(rect.origin, Size::new(0.0, 0.0)))
        };
        if let Some(no_deleted_notes) = self.no_deleted_notes_shown() {
            let (no_deleted_notes_at, _) = self.empty_places(no_deleted_notes, no_deleted_notes);
            descriptions.push(no_deleted_notes.describe(parent, shown(no_deleted_notes_at)));
        } else if let Some((no_notes, hint)) = self.no_notes_shown() {
            let (no_notes_at, hint_at) = self.empty_places(no_notes, hint);
            descriptions.push(no_notes.describe(parent, shown(no_notes_at)));
            descriptions.push(hint.describe(parent, shown(hint_at)));
        }
    }

    fn no_notes_shown(&self) -> Option<&(SidebarWords, SidebarWords)> {
        self.empty_lines
            .as_ref()
            .filter(|_| self.count == 0 && !self.shows_deleted && !self.searched)
    }

    fn no_deleted_notes_shown(&self) -> Option<&SidebarWords> {
        self.no_deleted_notes
            .as_ref()
            .filter(|_| self.count == 0 && self.shows_deleted)
    }

    fn lay_out_words(&mut self, fonts: &mut Fonts) {
        if self.no_deleted_notes.is_none() {
            self.no_deleted_notes = Some(SidebarWords::new(
                ControlId::new("no deleted notes", 0),
                NO_DELETED_NOTES.to_owned(),
                self.theme.sizes.list_first_line,
                fonts,
            ));
        }
        let style = self.theme.sizes.list_second_line;
        if self.empty_lines.is_none() {
            self.empty_lines = Some((
                SidebarWords::new(
                    ControlId::new("no notes", 0),
                    NO_NOTES.to_owned(),
                    self.theme.sizes.list_first_line,
                    fonts,
                ),
                SidebarWords::new(
                    ControlId::new("no notes hint", 0),
                    self.hint.to_owned(),
                    style,
                    fonts,
                ),
            ));
        }
    }

    fn empty_places(&self, no_notes: &SidebarWords, hint: &SidebarWords) -> (Rect, Rect) {
        let content = self.place.map_or(
            Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            |place| place.content,
        );
        let sizes = self.theme.sizes;
        let first_height = f32::from(sizes.list_first_line.line_height);
        let second_height = f32::from(sizes.list_second_line.line_height);
        let middle = content.origin.x + content.size.width / 2.0;
        let top = (content.origin.y + content.size.height / 2.0 - first_height).round();
        let centred = |width: f32, top: f32, height: f32| {
            Rect::new(
                Point::new((middle - width / 2.0).round(), top),
                Size::new(width, height),
            )
        };
        (
            centred(no_notes.width(), top, first_height),
            centred(
                hint.width(),
                top + first_height + f32::from(sizes.list_line_gap),
                second_height,
            ),
        )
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
