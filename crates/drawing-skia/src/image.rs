use drawing::FrameSize;

/// How many image pixels wide and tall an image is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageSize {
    /// The width, in image pixels.
    pub width: u16,
    /// The height, in image pixels.
    pub height: u16,
}

impl From<FrameSize> for ImageSize {
    fn from(size: FrameSize) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

/// The pixels a display list was drawn into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    size: ImageSize,
    premultiplied_rgba: Vec<u8>,
    skipped_glyph_count: usize,
}

impl Image {
    /// A clear image of `size`, for a renderer to draw a frame onto.
    #[must_use]
    pub fn blank(size: ImageSize) -> Self {
        Self {
            size,
            premultiplied_rgba: vec![0; usize::from(size.width) * usize::from(size.height) * 4],
            skipped_glyph_count: 0,
        }
    }

    /// The width, in pixels.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.size.width
    }

    /// The height, in pixels.
    #[must_use]
    pub const fn height(&self) -> u16 {
        self.size.height
    }

    /// The pixels, row by row from the top, four bytes each: red, green, blue and alpha, with the colours
    /// premultiplied by alpha.
    #[must_use]
    pub fn premultiplied_rgba(&self) -> &[u8] {
        &self.premultiplied_rgba
    }

    /// How many glyphs of the last frame were left blank: those of a font Skia cannot read, and those whose id is
    /// beyond the 65,536 Skia takes.
    #[must_use]
    pub const fn skipped_glyph_count(&self) -> usize {
        self.skipped_glyph_count
    }

    pub(crate) const fn set_skipped_glyph_count(&mut self, skipped_glyph_count: usize) {
        self.skipped_glyph_count = skipped_glyph_count;
    }

    pub(crate) const fn size(&self) -> ImageSize {
        self.size
    }

    pub(crate) fn premultiplied_rgba_mut(&mut self) -> &mut [u8] {
        &mut self.premultiplied_rgba
    }
}
