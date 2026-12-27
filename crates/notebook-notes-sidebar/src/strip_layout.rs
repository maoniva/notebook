use crate::theme::{STRIP_FOOT_SIDE_ROOM, STRIP_HEADER_BUTTON_SIDE, STRIP_HEADER_SIDE_ROOM};
use geometry::{Point, Rect, Size};

use crate::note_list::NoteListBands;

const ROWS_BELOW_COVERED_TOP: f32 = 86.0;
const ROWS_ABOVE_FOOT: f32 = 96.0;
const FOOT_GAP: f32 = 12.0;
const FOOT_HEIGHT: f32 = 46.0;
const FOOT_ABOVE_COVERED_BOTTOM: f32 = 14.0;
const FOOT_ABOVE_KEYBOARD: f32 = 12.0;
const HEADER_BUTTON_FALL_WITH_TITLE: f64 = 33.0;
const HEADER_BUTTON_RISE: f32 = 22.0;
const BAND_BELOW_COVERED_TOP: f32 = 2.0;

/// The room the notes sidebar has on a phone's strip.
///
/// It places the note list, the notebook's title, the note list filter button, the search field and New Note as the
/// Swift app's iPhone sidebar placed them, and the Appearance button before the note list filter button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotesSidebarOnStrip {
    /// Where the sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// How far down the platform covers the app area at the top, as the status bar does.
    pub covered_top: f32,
    /// How far up it covers it at the bottom, as the home indicator does.
    pub covered_bottom: f32,
    /// How far up from the sidebar's foot an on-screen keyboard reaches, 0 when none shows.
    pub keyboard: f32,
}

impl NotesSidebarOnStrip {
    /// The room the note list keeps above its first row and below its last, which it scrolls under the title and the
    /// foot through.
    #[must_use]
    pub fn list_bands(&self) -> NoteListBands {
        NoteListBands::Strip {
            above: self.covered_top + ROWS_BELOW_COVERED_TOP,
            below: self.covered_bottom + ROWS_ABOVE_FOOT + self.keyboard,
        }
    }

    /// Where the search field lies, at the foot of the sidebar, lifted above an on-screen keyboard.
    #[must_use]
    pub fn search_field(&self) -> Rect {
        let new_note = self.new_note();
        let left = self.content.origin.x + STRIP_FOOT_SIDE_ROOM;
        Rect::new(
            Point::new(left, new_note.origin.y),
            Size::new((new_note.origin.x - FOOT_GAP - left).max(0.0), FOOT_HEIGHT),
        )
    }

    /// Where New Note's circle lies, at the trailing end of the foot.
    #[must_use]
    pub fn new_note(&self) -> Rect {
        let content = self.content;
        let above = if self.keyboard > 0.0 {
            self.keyboard + FOOT_ABOVE_KEYBOARD
        } else {
            self.covered_bottom + FOOT_ABOVE_COVERED_BOTTOM
        };
        let bottom = content.origin.y + content.size.height - above;
        let right = content.origin.x + content.size.width - STRIP_FOOT_SIDE_ROOM;
        Rect::new(
            Point::new(right - FOOT_HEIGHT, bottom - FOOT_HEIGHT),
            Size::new(FOOT_HEIGHT, FOOT_HEIGHT),
        )
    }

    /// Where the note list filter button lies at the trailing end of the title's band, which falls with the title's top
    /// edge as it shrinks while the note list scrolls `scrolled` from its start.
    #[must_use]
    pub fn note_list_filter(&self, title_scale: f64) -> Rect {
        self.beside_title(title_scale, note_list_filter_left(self.content))
    }

    /// Where the Appearance button lies, before the note list filter button and level with it.
    #[must_use]
    pub fn appearance_button(&self, title_scale: f64) -> Rect {
        self.beside_title(title_scale, appearance_button_left(self.content))
    }

    fn beside_title(&self, title_scale: f64, left: f32) -> Rect {
        let top = self.content.origin.y
            + self.covered_top
            + BAND_BELOW_COVERED_TOP
            + geometry::pixels_from_f64(HEADER_BUTTON_FALL_WITH_TITLE * title_scale)
            - HEADER_BUTTON_RISE;
        Rect::new(
            Point::new(left, top),
            Size::new(STRIP_HEADER_BUTTON_SIDE, STRIP_HEADER_BUTTON_SIDE),
        )
    }
}

/// Where the Appearance button's leading edge lies on a phone's strip, which the notebook's title ends before.
pub fn appearance_button_left(content: Rect) -> f32 {
    note_list_filter_left(content) - STRIP_HEADER_BUTTON_SIDE
}

fn note_list_filter_left(content: Rect) -> f32 {
    content.origin.x + content.size.width - STRIP_HEADER_SIDE_ROOM - STRIP_HEADER_BUTTON_SIDE
}
