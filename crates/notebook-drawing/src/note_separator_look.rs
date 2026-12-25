use drawing::Colour;
use geometry::{WHOLE_SHARE, share_of_the_way};

use crate::theme::LEAST_NOTE_SEPARATOR_WIDTH;

/// How a notebook view's note separators look, apart from their colour and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteSeparatorLook {
    /// How opaque they are, in ten-thousandths of their colour's own opacity. At 0 nothing is drawn.
    pub opacity_share: u32,
    /// How wide they are, in ten-thousandths of the way from [`LEAST_NOTE_SEPARATOR_WIDTH`] to the width of the text.
    pub width_share: u32,
}

impl NoteSeparatorLook {
    /// As opaque as their colour and as wide as the text.
    pub const DEFAULT: Self = Self {
        opacity_share: WHOLE_SHARE,
        width_share: WHOLE_SHARE,
    };

    pub(crate) fn colour(self, colour: Colour) -> Option<Colour> {
        let alpha = share_of_the_way(0, u64::from(colour.alpha), self.opacity_share);
        let alpha = u8::try_from(alpha).unwrap_or(colour.alpha);
        (alpha > 0).then_some(Colour { alpha, ..colour })
    }

    pub(crate) fn width_in(self, text_width: u16) -> u16 {
        let least = LEAST_NOTE_SEPARATOR_WIDTH.min(text_width);
        let width = share_of_the_way(u64::from(least), u64::from(text_width), self.width_share);
        u16::try_from(width).unwrap_or(text_width)
    }
}
