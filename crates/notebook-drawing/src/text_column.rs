use geometry::{Insets, whole_pixels_at_most, whole_pixels_covering, whole_pixels_u16};

use crate::{DEFAULT_SIDE_MARGIN, TextLayoutEnvironment, TypeSettings};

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
    /// The default side margin, with nothing covered.
    pub const DEFAULT: Self = Self {
        side_margin: DEFAULT_SIDE_MARGIN,
        covered: 0,
    };

    /// The side margin given, clear of what the platform covers at the left and the right.
    #[must_use]
    pub fn clear_of(covered: Insets, side_margin: u16) -> Self {
        Self {
            side_margin,
            covered: whole_pixels_u16(whole_pixels_covering(covered.left.max(covered.right))),
        }
    }

    fn least_room(self) -> u16 {
        self.side_margin.max(self.covered)
    }
}

impl TextColumn {
    /// The whole of an app area `area_width` pixels wide.
    #[must_use]
    pub const fn whole_area(area_width: u16, widest_text: u16, sides: TextColumnSides) -> Self {
        Self {
            left: 0.0,
            width: area_width,
            widest_text,
            sides,
        }
    }

    /// The width text is laid out in.
    #[must_use]
    pub fn text_width(self) -> u16 {
        self.width
            .saturating_sub(self.sides.least_room().saturating_mul(2))
            .clamp(1, self.widest_text)
    }

    fn text_width_and_narrow_room(self) -> (u16, Option<u16>) {
        let text_width = self.text_width();
        let room = (self.width.saturating_sub(text_width) / 2).saturating_sub(self.sides.covered);
        (text_width, (room < DEFAULT_SIDE_MARGIN).then_some(room))
    }

    /// The text layout environment of this column with `type_settings`.
    #[must_use]
    pub fn text_layout_environment(self, type_settings: TypeSettings) -> TextLayoutEnvironment {
        let (text_width, narrow_room_beside_text) = self.text_width_and_narrow_room();
        TextLayoutEnvironment {
            text_width,
            narrow_room_beside_text,
            type_settings,
        }
    }

    /// Whether text laid out in this column needs no laying out again in `other`: the text is as wide in both, and the
    /// room beside it as narrow.
    #[must_use]
    pub fn lays_text_out_as(self, other: Self) -> bool {
        self.text_width_and_narrow_room() == other.text_width_and_narrow_room()
    }

    /// The left edge of the text in the app area, in whole pixels.
    #[must_use]
    pub fn text_left(self) -> i32 {
        let centred = f32::from(self.width.saturating_sub(self.text_width())) / 2.0;
        whole_pixels_at_most(self.left + centred)
    }
}
