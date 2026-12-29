use drawing::Colour;
use geometry::{Point, Rect, Size};
use interface_kit::Theme;
use notebook_editor::DatesRead;
use notebook_model::{NoteId, Time, TimeZone, written_day_words};

use crate::controls::InfoSidebarControls;
use crate::dates::date_words;
use crate::header_places::{HeaderRoom, NoteContentOnScreen, place_headers};
use crate::note_actions::NoteActionsOverlay;
use crate::theme::{
    HEADER_HEIGHT, HEADER_LEFT_PADDING, HEADER_RIGHT_PADDING, LINE_GAP, LINE_HEIGHT,
    NOTE_ACTIONS_GAP_TO_EDGE,
};

const CREATED: &str = "Created";
const WRITTEN: &str = "Written";
const EDITED: &str = "Edited";

/// A note the info sidebar may give a header: where its content lies on screen, which of the notebook's notes it is,
/// and its dates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderNote {
    /// Where its content lies on screen.
    pub content_on_screen: NoteContentOnScreen,
    /// Its place in the notebook, from 1.
    pub number: usize,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when one is set.
    pub written: Option<i32>,
}

/// How the info sidebar shows, apart from its notes.
///
/// It says where its content is laid out, what of it shows, how its dates read, how much of it shows while the chrome
/// fades, and the paper that backs it on a phone's strip.
#[derive(Clone, Debug, PartialEq)]
pub struct InfoSidebarLook {
    /// Where the sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The highest a header rises while its note's text runs on below it.
    pub pin_top: f32,
    /// Where the headers are cut at the top: the pin top below a header band, or the top of the app area on a phone's
    /// strip, where the paper fades them out.
    pub cut_top: f32,
    /// The wall clock's time now, which relative dates count from.
    pub now: Time,
    /// The time zone the dates are written in.
    pub time_zone: TimeZone,
    /// How the dates read.
    pub dates_read: DatesRead,
    /// The theme it is drawn in.
    pub theme: Theme,
    /// How much of it shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// The paper it is filled with on a phone's strip, where it is a pane of its own, and nothing where it lies
    /// beside the notebook view.
    pub strip_paper: Option<Colour>,
    /// What is open over the Note Actions button of a note's header: its menu, its calendar or a dialog.
    pub note_actions: Option<NoteActionsOverlay>,
    /// How many notes the notebook holds, among which each header is described by its note's place.
    pub note_count: usize,
    /// How the controls over its foot show, or nothing while the sidebar does not.
    pub controls: Option<InfoSidebarControls>,
}

impl InfoSidebarLook {
    /// A sidebar that shows nothing.
    pub const HIDDEN: Self = Self {
        content: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
        shown: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
        pin_top: 0.0,
        cut_top: 0.0,
        now: Time::from_unix_millis(0),
        time_zone: TimeZone::UTC,
        dates_read: DatesRead::Full,
        theme: Theme::LIGHT,
        opacity: u8::MAX,
        strip_paper: None,
        note_actions: None,
        note_count: 0,
        controls: None,
    };

    /// The part of the sidebar that shows below the cut at the top, which clips the headers.
    #[must_use]
    pub fn clip(&self) -> Rect {
        let top = self.shown.origin.y.max(self.cut_top);
        let bottom = self.shown.origin.y + self.shown.size.height;
        Rect::new(
            Point::new(self.shown.origin.x, top),
            Size::new(self.shown.size.width, (bottom - top).max(0.0)),
        )
    }

    pub(crate) fn note_actions_size(&self) -> Size {
        Size::new(
            f32::from(self.theme.sizes.sidebar_button_width),
            f32::from(self.theme.sizes.sidebar_button_height),
        )
    }
}

impl Default for InfoSidebarLook {
    fn default() -> Self {
        Self::HIDDEN
    }
}

/// One line of a header: its label and its date in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderLine {
    pub(crate) label: &'static str,
    pub(crate) date: String,
}

/// A note's header as it shows: its note, the note's place in the notebook, where it lies in the app area and its
/// two lines.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownHeader {
    pub(crate) note: NoteId,
    pub(crate) number: usize,
    pub(crate) place: Rect,
    pub(crate) lines: [HeaderLine; 2],
}

impl ShownHeader {
    /// The key its views are kept by while it shows.
    #[must_use]
    pub fn key(&self) -> u64 {
        header_key(self.note)
    }

    pub(crate) fn line_rect(&self, index: usize) -> Rect {
        let left = self.place.origin.x + HEADER_LEFT_PADDING;
        let right = self.place.origin.x + self.place.size.width - HEADER_RIGHT_PADDING;
        Rect::new(
            Point::new(left, line_top(self.place.origin.y, index)),
            Size::new((right - left).max(0.0), LINE_HEIGHT),
        )
    }

    pub(crate) fn note_actions_rect(&self, size: Size) -> Rect {
        Rect::new(
            Point::new(
                self.place.origin.x + self.place.size.width - NOTE_ACTIONS_GAP_TO_EDGE - size.width,
                self.place.origin.y + ((HEADER_HEIGHT - size.height) / 2.0).round(),
            ),
            size,
        )
    }
}

/// The headers that show for `notes` as `look` lays them out.
///
/// `notes` are in notebook order, with the one after the last in view when there is one. Each note has a header while any
/// of the header is in view, holding the note's Created line, or Written when a written day is set, and its Edited line,
/// its dates in words at the look's time now.
#[must_use]
pub fn shown_headers(notes: &[HeaderNote], look: &InfoSidebarLook) -> Vec<ShownHeader> {
    let contents: Vec<NoteContentOnScreen> =
        notes.iter().map(|note| note.content_on_screen).collect();
    let room = HeaderRoom {
        pin_top: look.pin_top,
        cut_top: look.cut_top,
        bottom: look.content.origin.y + look.content.size.height,
    };
    place_headers(&contents, room)
        .iter()
        .filter_map(|place| {
            let note = notes
                .iter()
                .find(|note| note.content_on_screen.note == place.note)?;
            let first_line = note.written.map_or_else(
                || HeaderLine {
                    label: CREATED,
                    date: date_words(note.created, look.now, &look.time_zone, look.dates_read),
                },
                |day| HeaderLine {
                    label: WRITTEN,
                    date: written_day_words(day, look.now, &look.time_zone),
                },
            );
            Some(ShownHeader {
                note: note.content_on_screen.note,
                number: note.number,
                place: Rect::new(
                    Point::new(look.content.origin.x, place.top),
                    Size::new(look.content.size.width, HEADER_HEIGHT),
                ),
                lines: [
                    first_line,
                    HeaderLine {
                        label: EDITED,
                        date: date_words(note.modified, look.now, &look.time_zone, look.dates_read),
                    },
                ],
            })
        })
        .collect()
}

fn line_top(header_top: f32, index: usize) -> f32 {
    let lines_height = LINE_HEIGHT.mul_add(2.0, LINE_GAP);
    let first = header_top + ((HEADER_HEIGHT - lines_height) / 2.0).round();
    if index == 0 {
        first
    } else {
        first + LINE_HEIGHT + LINE_GAP
    }
}

fn header_key(note: NoteId) -> u64 {
    let hash = note
        .id()
        .to_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    hash.max(1)
}
