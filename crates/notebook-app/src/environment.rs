use drawing::Colour;
use geometry::whole_pixels_at_most;
use host_contract::{Appearance, HostState};
use notebook_drawing::{NoteSeparatorLook, SIDE_MARGIN, Theme, ViewportPicture};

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
}

impl TextColumn {
    /// The whole app area's width.
    pub fn whole_area(state: &HostState, widest_text: u16) -> Self {
        Self {
            left: 0.0,
            width: area_width(state),
            widest_text,
        }
    }

    /// The width text is laid out in.
    pub fn text_width(self) -> u16 {
        self.width
            .saturating_sub(SIDE_MARGIN * 2)
            .clamp(1, self.widest_text)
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
        viewport_below_content_origin: 0,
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
