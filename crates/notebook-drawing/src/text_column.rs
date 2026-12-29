use geometry::whole_pixels_at_most;

use crate::SIDE_MARGIN;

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
    /// The whole of an app area `area_width` pixels wide.
    #[must_use]
    pub const fn whole_area(area_width: u16, widest_text: u16) -> Self {
        Self {
            left: 0.0,
            width: area_width,
            widest_text,
        }
    }

    /// The width text is laid out in.
    #[must_use]
    pub fn text_width(self) -> u16 {
        self.width
            .saturating_sub(SIDE_MARGIN * 2)
            .clamp(1, self.widest_text)
    }

    /// The left edge of the text in the app area, in whole pixels.
    #[must_use]
    pub fn text_left(self) -> i32 {
        let centred = f32::from(self.width.saturating_sub(self.text_width())) / 2.0;
        whole_pixels_at_most(self.left + centred)
    }
}
