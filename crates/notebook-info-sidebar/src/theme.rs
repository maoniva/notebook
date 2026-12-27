use text_layout::{FontFamily, ParagraphStyle};

pub const HEADER_LEFT_PADDING: f32 = 16.0;

pub const HEADER_RIGHT_PADDING: f32 = 8.0;

pub const LINE_HEIGHT: f32 = 16.0;

pub const LINE_GAP: f32 = 2.0;

pub const LABEL_WIDTH: f32 = 48.0;

pub const LABEL_GAP: f32 = 6.0;

pub const LABEL_INK_PERCENT: u16 = 26;

pub const DATE_INK_PERCENT: u16 = 50;

pub const LABEL_STYLE: ParagraphStyle = ParagraphStyle {
    family: FontFamily::System,
    font_size: 10,
    line_height: 16,
    weight: 500,
    bold_weight: 750,
};

pub const DATE_STYLE: ParagraphStyle = ParagraphStyle {
    family: FontFamily::System,
    font_size: 11,
    line_height: 16,
    weight: 400,
    bold_weight: 750,
};

pub const NOTE_ACTIONS_GAP_TO_EDGE: f32 = 8.0;

/// How tall a note's header is.
pub const HEADER_HEIGHT: f32 = 44.0;

/// The highest a header of a note being read rises with a mouse: below the sidebar's header band of 42, and 12
/// more.
pub const PIN_TOP_WITH_A_MOUSE: f32 = 54.0;
