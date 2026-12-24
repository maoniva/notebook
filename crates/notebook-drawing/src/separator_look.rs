use drawing::Colour;
use geometry::whole_pixels_u16;

const WHOLE_SHARE: u32 = 10_000;
const NARROWEST: u32 = 40;

/// How a notebook view's note separators look, apart from their colour and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SeparatorLook {
    /// How opaque they are, in ten-thousandths of their colour's own opacity. At 0 nothing is drawn.
    pub opacity: u32,
    /// How wide they are, in ten-thousandths of the way from 40 pixels to the width of the text.
    pub width: u32,
}

impl SeparatorLook {
    /// As opaque as their colour and as wide as the text.
    pub const DEFAULT: Self = Self {
        opacity: WHOLE_SHARE,
        width: WHOLE_SHARE,
    };

    pub(crate) fn colour(self, colour: Colour) -> Option<Colour> {
        let alpha = u8::try_from(share_of(u32::from(colour.alpha), self.opacity)).ok()?;
        (alpha > 0).then_some(Colour { alpha, ..colour })
    }

    pub(crate) fn width_in(self, text_width: u16) -> u16 {
        let text_width = u32::from(text_width);
        let narrowest = NARROWEST.min(text_width);
        whole_pixels_u16(narrowest + share_of(text_width - narrowest, self.width))
    }
}

const fn share_of(whole: u32, share: u32) -> u32 {
    (whole * share + WHOLE_SHARE / 2) / WHOLE_SHARE
}
