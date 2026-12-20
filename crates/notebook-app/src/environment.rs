use drawing::Colour;
use geometry::whole_pixels_at_most;
use host_contract::{Appearance, HostState};
use notebook_drawing::{LONGEST_TEXT_WIDTH, SIDE_MARGIN, Theme, Typography, ViewportPicture};
use text_layout::TextLayoutEnvironment;

/// The part of the app area the notebook view lays its text in, with the side margin on each side: the whole area
/// with no sidebars beside it, and the middle part between them with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextColumn {
    /// Its left edge in the app area, which may lie between pixels while a sidebar pushes it.
    pub left: f32,
    /// Its width, in whole pixels.
    pub width: u16,
}

impl TextColumn {
    /// The whole app area's width.
    pub fn whole_area(state: &HostState) -> Self {
        Self {
            left: 0.0,
            width: area_width(state),
        }
    }

    fn text_width(self) -> u16 {
        self.width
            .saturating_sub(SIDE_MARGIN * 2)
            .clamp(1, LONGEST_TEXT_WIDTH)
    }

    fn text_left(self) -> i32 {
        let centred = f32::from(self.width.saturating_sub(self.text_width())) / 2.0;
        whole_pixels_at_most(self.left + centred)
    }
}

pub fn area_width(state: &HostState) -> u16 {
    u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0)
}

pub fn text_layout_environment(column: TextColumn, text_size: u16) -> TextLayoutEnvironment {
    TextLayoutEnvironment {
        text_width: column.text_width(),
        text_size,
    }
}

pub fn body_line_height(text_size: u16) -> u16 {
    Typography::at_text_size(text_size)
        .body
        .paragraph
        .line_height
}

pub fn picture(state: &HostState, column: TextColumn) -> ViewportPicture {
    ViewportPicture {
        area: state.area.size,
        text_left: column.text_left(),
        text_width: column.text_width(),
        theme: theme(state),
        bounce: 0,
        scroller_fraction: 0.0,
    }
}

/// The paper the app is drawn on in `state`'s appearance.
pub const fn paper(state: &HostState) -> Colour {
    theme(state).paper
}

const fn theme(state: &HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}
