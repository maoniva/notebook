use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostEvent, HostRequest, HostTime, KeyConventions, ScrollerName};
use interface_kit::{
    ControlDescriptions, ControlId, List, ListActivation, ListPlace, ListRow, Theme,
};
use notebook_editor::Action;
use notebook_model::{NoteId, Time};
use notebook_store::NoteSummary;
use text_layout::{Fonts, TextColours};

use crate::count_line::SidebarWords;
use crate::row_date::row_date;

/// How far below the sidebar's top the note list starts: below the header band, where the button that opens the
/// sidebar sits.
const HEADER_BAND: f32 = 42.0;
/// The band at the sidebar's foot that holds the count line.
const COUNT_BAND: f32 = 30.0;
/// The room the list keeps clear above its first row and below its last.
const ROOM_ABOVE_ROWS: f32 = 4.0;
const ROOM_BELOW_ROWS: f32 = 8.0;
/// What a row of a blank note reads, which has no note preview.
const BLANK_NOTE_ROW: &str = "New Note";
/// What an empty notebook says in place of rows.
const NO_NOTES: &str = "No Notes";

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteListResponse {
    /// The event was the note list's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The action the event names, such as going to a note.
    pub action: Option<Action>,
}

/// The list of the current notebook's notes in the notes sidebar, with a count line under it.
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
    count_line: Option<SidebarWords>,
    empty_lines: Option<(SidebarWords, SidebarWords)>,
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
            count_line: None,
            empty_lines: None,
        }
    }

    /// Puts it in the notes sidebar where `place` says, with a row for each of `note_count` notes.
    pub fn place(&mut self, place: NoteListPlace, note_count: usize) {
        self.place = Some(place);
        self.count = note_count;
        let content = place.content;
        let region = Rect::new(
            Point::new(content.origin.x, content.origin.y + HEADER_BAND),
            Size::new(
                content.size.width,
                (content.size.height - HEADER_BAND - COUNT_BAND).max(0.0),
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

    /// Gives the list the rows that show of `notes`, the notebook's notes in order, with their dates as they read
    /// at `now`, and lays out the count line.
    pub fn give_rows(&mut self, notes: &[NoteSummary], now: Time, fonts: &mut Fonts) {
        let wanted = self.list.rows_wanted();
        let rows = notes
            .get(wanted.clone())
            .unwrap_or_default()
            .iter()
            .map(|note| ListRow {
                key: row_key(note.id),
                first_line: note
                    .preview
                    .clone()
                    .unwrap_or_else(|| BLANK_NOTE_ROW.to_owned()),
                second_line: Some(row_date(note.created, now)),
            })
            .collect();
        self.list.set_rows(wanted.start, rows, fonts);
        self.lay_out_words(fonts);
    }

    /// Marks the row of the note being read, `note` among the notes in order, and reveals it when it changed: over
    /// a short ease, or at once when no row was marked before, as when the sidebar opens.
    pub fn follow_note_read(&mut self, note: Option<usize>, time: HostTime) -> bool {
        let marked_before = self.list.marked();
        let changed = self.list.mark(note);
        match note.filter(|_| changed) {
            Some(note) if marked_before.is_some() => self.list.reveal(note, time),
            Some(note) => self.list.reveal_at_once(note),
            None => {}
        }
        changed
    }

    /// Takes the events that are its own, and names the action a press on a row makes: going to its note among
    /// `notes`, the notebook's notes in order.
    pub fn handle_event(&mut self, event: &HostEvent, notes: &[NoteSummary]) -> NoteListResponse {
        let response = self.list.handle_event(event);
        let action = response.activated.and_then(|activated| {
            let ListActivation::Row(row) = activated;
            notes.get(row).map(|note| Action::GoToNote(note.id))
        });
        NoteListResponse {
            taken: response.taken,
            redraw: response.redraw,
            action,
        }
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

    /// Adds it to a display list over the sidebar's `paper`: its rows, and the count line or what an empty notebook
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
        if let Some((no_notes, hint)) = self.empty_lines.as_ref().filter(|_| self.count == 0) {
            let (no_notes_at, hint_at) = self.empty_places(no_notes, hint);
            no_notes.draw(no_notes_at.origin, secondary, &mut words);
            hint.draw(hint_at.origin, secondary, &mut words);
        } else if let Some(count_line) = self.count_line.as_ref() {
            count_line.draw(
                self.count_line_rect(count_line).origin,
                secondary,
                &mut words,
            );
        }
        display_list.push(drawing::DisplayItem::Clip {
            rect: place.shown,
            corner_radius: 0.0,
            items: words,
        });
    }

    /// Adds the list and its rows inside `parent`, the notes sidebar, then the count line, or what an empty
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
        if let Some((no_notes, hint)) = self.empty_lines.as_ref().filter(|_| self.count == 0) {
            let (no_notes_at, hint_at) = self.empty_places(no_notes, hint);
            descriptions.push(no_notes.describe(parent, shown(no_notes_at)));
            descriptions.push(hint.describe(parent, shown(hint_at)));
        } else if let Some(count_line) = self.count_line.as_ref() {
            descriptions.push(count_line.describe(parent, shown(self.count_line_rect(count_line))));
        }
    }

    fn lay_out_words(&mut self, fonts: &mut Fonts) {
        let style = self.theme.sizes.list_second_line;
        let counted = match self.count {
            1 => "1 note".to_owned(),
            count => format!("{count} notes"),
        };
        if !self
            .count_line
            .as_ref()
            .is_some_and(|line| line.says(&counted))
        {
            let id = ControlId::new("note count", 0);
            self.count_line = Some(SidebarWords::new(id, counted, style, fonts));
        }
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

    fn count_line_rect(&self, count_line: &SidebarWords) -> Rect {
        let content = self.place.map_or(
            Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            |place| place.content,
        );
        let sizes = self.theme.sizes;
        let line_height = f32::from(sizes.list_second_line.line_height);
        let left = content.origin.x + f32::from(sizes.list_side_inset + sizes.list_line_inset);
        let top = content.origin.y + content.size.height - f32::midpoint(COUNT_BAND, line_height);
        Rect::new(
            Point::new(left, top.round()),
            Size::new(count_line.width(), line_height),
        )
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

/// The part of a note's row's id: the same for the note wherever its row is, and never 0, which is the list's own.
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
