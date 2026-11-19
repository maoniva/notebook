use geometry::whole_pixels_at_most;
use host_contract::{Appearance, HostState};
use notebook_drawing::{Theme, Typography, ViewportPicture};
use text_layout::TextLayoutEnvironment;

use crate::settings::{LONGEST_TEXT_WIDTH, SIDE_MARGIN, TEXT_SIZE};

pub fn area_width(state: HostState) -> u16 {
    u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0)
}

pub fn text_layout_environment(state: HostState) -> TextLayoutEnvironment {
    TextLayoutEnvironment {
        text_width: area_width(state)
            .saturating_sub(SIDE_MARGIN * 2)
            .clamp(1, LONGEST_TEXT_WIDTH),
        text_size: TEXT_SIZE,
    }
}

pub fn body_line_height() -> u16 {
    Typography::at_text_size(TEXT_SIZE)
        .body
        .paragraph
        .line_height
}

pub fn picture(state: HostState) -> ViewportPicture {
    let text_width = text_layout_environment(state).text_width;
    ViewportPicture {
        area: state.area.size,
        text_left: area_width(state).saturating_sub(text_width) / 2,
        text_width,
        theme: match state.preferences.appearance {
            Appearance::Light => Theme::LIGHT,
            Appearance::Dark => Theme::DARK,
        },
        bounce: 0,
    }
}
