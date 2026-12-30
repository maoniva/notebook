use drawing::Colour;
use geometry::whole_pixels_at_most;
use host_contract::{Appearance, HostState};
use notebook_drawing::{NoteSeparatorLook, TextColumn, Theme, ViewportPicture};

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
