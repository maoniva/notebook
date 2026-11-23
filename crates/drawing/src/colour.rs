/// A colour in sRGB, with an alpha that is not premultiplied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour {
    /// The red channel.
    pub red: u8,
    /// The green channel.
    pub green: u8,
    /// The blue channel.
    pub blue: u8,
    /// How opaque the colour is, from 0 for clear to 255 for opaque.
    pub alpha: u8,
}

impl Colour {
    /// Opaque black.
    pub const BLACK: Self = Self::opaque(0, 0, 0);
    /// Opaque white.
    pub const WHITE: Self = Self::opaque(255, 255, 255);

    /// The opaque colour with these channels.
    #[must_use]
    pub const fn opaque(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 255,
        }
    }

    /// This colour laid over the opaque colour `under`, as one opaque colour: each channel mixed by this colour's
    /// alpha, in sRGB, as the renderer blends a fill over what is drawn before it.
    #[must_use]
    pub fn over(self, under: Self) -> Self {
        let alpha = u16::from(self.alpha);
        let mix = |top: u8, bottom: u8| {
            let mixed = (u16::from(top) * alpha + u16::from(bottom) * (255 - alpha) + 127) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        Self::opaque(
            mix(self.red, under.red),
            mix(self.green, under.green),
            mix(self.blue, under.blue),
        )
    }
}
