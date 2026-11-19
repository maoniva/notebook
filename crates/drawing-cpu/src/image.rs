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

impl Image {
    pub(crate) const fn new(pixmap: Pixmap, skipped_glyph_count: usize) -> Self {
        Self {
            pixmap,
            skipped_glyph_count,
        }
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
