use text_layout::{FontFamily, ParagraphStyle};

/// The room between the header band beside the notebook view, as tall as the theme's `header_band_height`, and the
/// first row.
pub const NOTE_LIST_ROOM_BELOW_HEADER_BAND: f32 = 4.0;

/// The room between the last row and the notes sidebar controls once the note list is scrolled to its end.
pub const NOTE_LIST_ROOM_ABOVE_CONTROLS: f32 = 24.0;

/// The least height of the notes sidebar controls.
pub const CONTROLS_LEAST_HEIGHT: f32 = 36.0;

/// How far New Note's + is turned to be the X that closes search, in degrees clockwise.
pub const PLUS_TURNED_TO_CLOSE: f32 = 45.0;

pub const SWITCHER_INSET: f32 = 14.0;

pub const SWITCHER_GAP: f32 = 6.0;

pub const SWITCHER_CHEVRONS_SIZE: f32 = 12.0;

pub const SWITCHER_NAME_WEIGHT: u16 = 600;

pub const SWITCHER_NAME_BOLD_WEIGHT: u16 = 700;

pub const HEADER_BUTTON_GAP_TO_EDGE: f32 = 8.0;

pub const STRIP_HEADER_BUTTON_PICTURE: u16 = 20;

pub const STRIP_HEADER_BUTTON_SIDE: f32 = 44.0;

pub const STRIP_HEADER_SIDE_ROOM: f32 = 12.0;

pub const STRIP_HEADER_BUTTON_BELOW_COVERED_TOP: f32 = 2.0;

pub const STRIP_ROWS_BELOW_HEADER_BUTTON: f32 = 8.0;

/// The type of the note list's heading on a phone's strip.
pub const STRIP_HEADING: ParagraphStyle = ParagraphStyle {
    family: FontFamily::System,
    font_size: 22,
    line_height: 28,
    weight: 700,
    bold_weight: 750,
};

pub const STRIP_HEADING_GAP_TO_BUTTON: f32 = 12.0;

pub const SEARCH_PICTURE_ROUND: f32 = 3.31;
