use drawing::FrameSize;
use skia_safe::{AlphaType, ColorType, ImageInfo};

/// How many image pixels wide and tall an image is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageSize {
    /// The width, in image pixels.
    pub width: u16,
    /// The height, in image pixels.
    pub height: u16,
}

impl ImageSize {
    pub(crate) fn skia_info_of_premultiplied_rgba(self) -> ImageInfo {
        ImageInfo::new(
            (i32::from(self.width), i32::from(self.height)),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        )
    }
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
}

impl Image {
    /// A clear image of `size`, for a renderer to draw a frame onto.
    #[must_use]
    pub fn blank(size: ImageSize) -> Self {
        Self {
            size,
            premultiplied_rgba: vec![0; usize::from(size.width) * usize::from(size.height) * 4],
        }
    }

    /// An image of `size` holding `pixels`, row by row from the top, four bytes each: red, green, blue and alpha,
    /// with the colours premultiplied by alpha. `None` when `pixels` holds a different number of bytes.
    #[must_use]
    pub fn from_premultiplied_rgba(size: ImageSize, pixels: &[u8]) -> Option<Self> {
        let image = Self::blank(size);
        (image.premultiplied_rgba.len() == pixels.len()).then(|| Self {
            size,
            premultiplied_rgba: pixels.to_vec(),
        })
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

    pub(crate) const fn size(&self) -> ImageSize {
        self.size
    }

    #[cfg(any(
        feature = "vulkan",
        feature = "metal",
        feature = "graphite-vulkan",
        feature = "graphite-metal"
    ))]
    pub(crate) fn read_back_through_engine(
        size: ImageSize,
        read: impl FnOnce(&ImageInfo, &mut [u8], usize) -> bool,
    ) -> Option<Self> {
        let mut image = Self::blank(size);
        let row_bytes = usize::from(size.width) * 4;
        read(
            &size.skia_info_of_premultiplied_rgba(),
            &mut image.premultiplied_rgba,
            row_bytes,
        )
        .then_some(image)
    }

    pub(crate) fn premultiplied_rgba_mut(&mut self) -> &mut [u8] {
        &mut self.premultiplied_rgba
    }

    /// The image as a PNG file, whose colours are not premultiplied.
    ///
    /// # Panics
    ///
    /// Panics if the PNG encoder fails, which it does only when it cannot write, and it writes to memory.
    #[must_use]
    pub fn into_png(self) -> Vec<u8> {
        let mut png_bytes = Vec::new();
        let mut encoder = png::Encoder::new(
            &mut png_bytes,
            u32::from(self.size.width),
            u32::from(self.size.height),
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| {
                writer.write_image_data(&unpremultiplied(&self.premultiplied_rgba))?;
                writer.finish()
            })
            .unwrap_or_else(|error| panic!("encoding a PNG in memory failed: {error}"));
        png_bytes
    }
}

fn unpremultiplied(premultiplied_rgba: &[u8]) -> Vec<u8> {
    premultiplied_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            let unpremultiply = |channel: u8| {
                if alpha == 0 {
                    0
                } else {
                    let unpremultiplied =
                        (u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha);
                    u8::try_from(unpremultiplied).unwrap_or(u8::MAX)
                }
            };
            [
                unpremultiply(red),
                unpremultiply(green),
                unpremultiply(blue),
                alpha,
            ]
        })
        .collect()
}
