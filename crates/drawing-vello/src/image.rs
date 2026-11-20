use drawing::FrameSize;
use vello_cpu::Pixmap;

/// How many image pixels wide and tall an image is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageSize {
    /// The width, in image pixels.
    pub width: u16,
    /// The height, in image pixels.
    pub height: u16,
}

/// The pixels a display list was drawn into.
#[derive(Clone, Debug)]
pub struct Image {
    pixmap: Pixmap,
    skipped_glyph_count: usize,
}

impl From<FrameSize> for ImageSize {
    fn from(size: FrameSize) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

impl Image {
    /// A clear image of `size`, for a renderer to draw a frame onto.
    #[must_use]
    pub fn blank(size: ImageSize) -> Self {
        Self {
            pixmap: Pixmap::new(size.width, size.height),
            skipped_glyph_count: 0,
        }
    }

    /// An image of `size` holding `pixels`, row by row from the top, four bytes each: red, green, blue and alpha,
    /// with the colours premultiplied by alpha. `None` when `pixels` holds a different number of bytes.
    #[must_use]
    pub fn from_premultiplied_rgba(size: ImageSize, pixels: &[u8]) -> Option<Self> {
        let mut image = Self::blank(size);
        let bytes = image.pixmap.data_as_u8_slice_mut();
        if bytes.len() != pixels.len() {
            return None;
        }
        bytes.copy_from_slice(pixels);
        Some(image)
    }

    pub(crate) const fn pixmap_mut(&mut self) -> &mut Pixmap {
        &mut self.pixmap
    }

    pub(crate) const fn set_skipped_glyph_count(&mut self, skipped_glyph_count: usize) {
        self.skipped_glyph_count = skipped_glyph_count;
    }

    /// The width, in pixels.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.pixmap.width()
    }

    /// The height, in pixels.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.pixmap.height()
    }

    /// The pixels, row by row from the top, four bytes each: red, green, blue and alpha, with the colours
    /// premultiplied by alpha.
    #[must_use]
    pub fn premultiplied_rgba(&self) -> &[u8] {
        self.pixmap.data_as_u8_slice()
    }

    /// How many glyphs were left blank because their font could not draw them.
    #[must_use]
    pub const fn skipped_glyph_count(&self) -> usize {
        self.skipped_glyph_count
    }

    /// The image as a PNG file.
    ///
    /// # Panics
    ///
    /// Panics if the PNG encoder fails, which it does only when it cannot write, and it writes to memory.
    #[must_use]
    pub fn into_png(self) -> Vec<u8> {
        self.pixmap
            .into_png()
            .unwrap_or_else(|error| panic!("encoding a PNG in memory failed: {error}"))
    }
}
