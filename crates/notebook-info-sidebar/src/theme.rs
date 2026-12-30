use std::time::Duration;

use geometry::Size;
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

pub const MOST_A_NOTE_INFO_HEADER_REACHES_BELOW_ITS_NOTE: f32 = HEADER_HEIGHT;

/// How far below the header band, as tall as the kit theme's `header_band_height`, a note info header is held, while
/// its note's text runs on below it, where the sidebar lies beside the notebook view.
pub const PIN_TOP_BELOW_HEADER_BAND: f32 = 12.0;

/// How far below the part the platform covers at the top a note info header is held, while its note's text runs on
/// below it, on a phone's strip, where the sidebar has no header band.
pub const PIN_TOP_BELOW_COVERED_TOP: f32 = 12.0;

/// The ink of the label of a pressed switch, which is that of the headers' dates.
pub const PRESSED_SWITCH_LABEL_INK_PERCENT: u16 = DATE_INK_PERCENT;

pub const PRESSED_SWITCH_LABEL_PADDING: Size = Size::new(12.0, 6.0);

/// How opaque the capsule of paper behind the label of a pressed switch is, so that a header it lies over shows through
/// only faintly.
pub const PRESSED_SWITCH_LABEL_FILL_PERCENT: u16 = 90;

pub const PRESSED_SWITCH_LABEL_FADE_IN_MILLIS: u16 = 120;

pub const PRESSED_SWITCH_LABEL_FADE_OUT_MILLIS: u16 = 300;

/// How long the label of a pressed switch shows before it fades out.
pub const PRESSED_SWITCH_LABEL_SHOWS_FOR: Duration = Duration::from_secs(2);
