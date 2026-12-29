use drawing::Colour;
use geometry::{whole_pixels_at_most, whole_pixels_covering};
use host_contract::{Appearance, HostState};
use notebook_drawing::{DEFAULT_SIDE_MARGIN, NoteSeparatorLook, Theme, ViewportPicture};

/// The part of the app area the notebook view lays its text in, with the side margin on each side: the whole area
/// with no sidebars beside it, and the middle part between them with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextColumn {
    /// Its left edge in the app area, which may lie between pixels while a sidebar pushes it.
    pub left: f32,
    /// Its width, in whole pixels.
    pub width: u16,
    /// The widest text is laid out in it, in whole pixels.
    pub widest_text: u16,
    /// The room it keeps at each side of the text.
    pub sides: TextColumnSides,
}

/// The room a text column keeps at each side of its text, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextColumnSides {
    /// The side margin.
    pub side_margin: u16,
    /// The most the platform covers at a side, which the text keeps clear of where the side margin is narrower.
    pub covered: u16,
}

impl TextColumnSides {
    /// The side margin given, clear of what the platform covers in `state`.
    pub fn of(state: &HostState, side_margin: u16) -> Self {
        let covered = state.area.covered;
        Self {
            side_margin,
            covered: u16::try_from(whole_pixels_covering(covered.left.max(covered.right)))
                .unwrap_or(u16::MAX),
        }
    }

    fn least_room(self) -> u16 {
        self.side_margin.max(self.covered)
    }
}

impl TextColumn {
    /// The whole app area's width.
    pub fn whole_area(state: &HostState, widest_text: u16, sides: TextColumnSides) -> Self {
        Self {
            left: 0.0,
            width: area_width(state),
            widest_text,
            sides,
        }
    }

    /// The width text is laid out in.
    pub fn text_width(self) -> u16 {
        self.width
            .saturating_sub(self.sides.least_room().saturating_mul(2))
            .clamp(1, self.widest_text)
    }

    /// The room beside the text that can be seen, as a text layout environment holds it.
    pub fn room_beside_text(self) -> u16 {
        (self.width.saturating_sub(self.text_width()) / 2)
            .saturating_sub(self.sides.covered)
            .min(DEFAULT_SIDE_MARGIN)
    }

    /// The left edge of the text in the app area, in whole pixels.
    pub fn text_left(self) -> i32 {
        let centred = f32::from(self.width.saturating_sub(self.text_width())) / 2.0;
        whole_pixels_at_most(self.left + centred)
    }
}

pub fn area_width(state: &HostState) -> u16 {
    u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0)
}

pub fn picture(
    state: &HostState,
    column: TextColumn,
    note_separator: NoteSeparatorLook,
) -> ViewportPicture {
    ViewportPicture {
        area: state.area.size,
        text_left: column.text_left(),
        text_width: column.text_width(),
        theme: theme(state),
        bounce: 0,
        scroller_fraction: 0.0,
        note_separator,
    }
}

/// The paper the app is drawn on in `state`'s appearance.
pub const fn paper(state: &HostState) -> Colour {
    theme(state).paper
}

/// The colours of `state`'s appearance.
pub const fn theme(state: &HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}
