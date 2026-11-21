use geometry::whole_pixels_at_most;
use host_contract::{Appearance, HostState};
use notebook_drawing::{LONGEST_TEXT_WIDTH, SIDE_MARGIN, Theme, Typography, ViewportPicture};
use text_layout::TextLayoutEnvironment;

pub fn area_width(state: HostState) -> u16 {
    u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0)
}

fn text_width(state: HostState) -> u16 {
    area_width(state)
        .saturating_sub(SIDE_MARGIN * 2)
        .clamp(1, LONGEST_TEXT_WIDTH)
}

pub fn text_layout_environment(state: HostState, text_size: u16) -> TextLayoutEnvironment {
    TextLayoutEnvironment {
        text_width: text_width(state),
        text_size,
    }
}

pub fn body_line_height(text_size: u16) -> u16 {
    Typography::at_text_size(text_size)
        .body
        .paragraph
        .line_height
}

pub fn picture(state: HostState) -> ViewportPicture {
    let text_width = text_width(state);
    ViewportPicture {
        area: state.area.size,
        text_left: area_width(state).saturating_sub(text_width) / 2,
        text_width,
        theme: match state.preferences.appearance {
            Appearance::Light => Theme::LIGHT,
            Appearance::Dark => Theme::DARK,
        },
        bounce: 0,
        scroller_fraction: 0.0,
    }
}
