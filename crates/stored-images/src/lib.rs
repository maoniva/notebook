//! Comparing a frame with its stored image, by the one rule the script runner, the script driver and the tools that
//! run the real program share (`docs/design/scripts.md`, "Stored images").
//!
//! A stored image is drawn by the processor renderer. A frame drawn on the processor matches it exactly, and one
//! drawn on the graphics card matches it by the counted pixel rule: at most [`GRAPHICS_CARD_PIXELS_DIFFERING`] of its
//! pixels may differ by more than [`COUNTED_CHANNEL_DIFFERENCE`] in a channel.
//! `UPDATE_STORED_IMAGES` names the scripts whose stored images are written in place of compared, or among a
//! renderer's own tests the stored images themselves.

mod update;

use std::io::Write;
use std::path::{Path, PathBuf};

pub use update::StoredImageUpdate;

/// How much a channel may differ before the counted pixel rule counts the pixel.
///
/// It applies to a frame drawn on the graphics card, or on its software driver, against the stored image the
/// processor renderer drew.
pub const COUNTED_CHANNEL_DIFFERENCE: u8 = 4;

/// The counted pixel rule: the most pixels that may differ by more than [`COUNTED_CHANNEL_DIFFERENCE`] in a channel.
///
/// It applies to a frame drawn on the graphics card, or on its software driver, against the stored image the
/// processor renderer drew.
///
/// Skia draws the edges of shapes and glyphs a little differently on the graphics card than on the processor, so the
/// pixels that differ sit on edges, and their count follows what is drawn, not the frame's size. The number is the
/// largest count measured over every frame compared, with half again added (`docs/design/scripts.md`, "Stored
/// images").
pub const GRAPHICS_CARD_PIXELS_DIFFERING: usize = 995;

const PIXELS_COMPARED_AT_ONCE: usize = 64;

const DRAWN_IMAGES_FOLDER: &str = "/var/tmp/notebook-rust/drawn-images";
const DRAWN_IMAGES_FOLDER_VARIABLE: &str = "NOTEBOOK_DRAWN_IMAGES_FOLDER";

/// Which renderer drew a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawnOn {
    /// The processor renderer, which draws the stored images.
    Processor,
    /// The graphics card, or its software driver.
    GraphicsCard,
}

impl DrawnOn {
    /// How much a channel of a pixel of a frame drawn here may differ from its stored image before the pixel counts.
    #[must_use]
    pub const fn channel_difference(self) -> u8 {
        match self {
            Self::Processor => 0,
            Self::GraphicsCard => COUNTED_CHANNEL_DIFFERENCE,
        }
    }

    /// The most pixels of a frame drawn here that may differ from its stored image by more than
    /// [`Self::channel_difference`] in a channel.
    #[must_use]
    pub const fn pixels_differing(self) -> usize {
        match self {
            Self::Processor => 0,
            Self::GraphicsCard => GRAPHICS_CARD_PIXELS_DIFFERING,
        }
    }
}

/// A frame, as a PNG, to compare with the stored image `name`.
#[derive(Clone, Copy, Debug)]
pub struct DrawnImage<'a> {
    /// The stored image's name, its file name without `.png`.
    pub name: &'a str,
    /// The frame, encoded as a PNG.
    pub png: &'a [u8],
    /// Which renderer drew the frame.
    pub drawn_on: DrawnOn,
}

#[derive(Clone, Debug)]
enum UpdateNames {
    Script(String),
    Image,
}

/// The stored images of one script, or of a renderer's own tests: those in a folder `stored-images`.
#[derive(Clone, Debug)]
pub struct StoredImages {
    scripts_folder: PathBuf,
    named_by: UpdateNames,
    update: StoredImageUpdate,
    drawn_images_folder: PathBuf,
}

impl StoredImages {
    /// The stored images of the script in the file `script_file`, written in place of compared when `update` names
    /// the script.
    #[must_use]
    pub fn of_script(script_file: &Path, update: StoredImageUpdate) -> Self {
        Self {
            scripts_folder: script_file
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf(),
            named_by: UpdateNames::Script(
                script_file
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            update,
            drawn_images_folder: PathBuf::from(DRAWN_IMAGES_FOLDER),
        }
    }

    /// The stored images of a renderer's own tests, in the folder `stored-images` of `tests_folder`, each written in
    /// place of compared when `update` names it, such as `UPDATE_STORED_IMAGES=paragraph`.
    #[must_use]
    pub fn of_renderer_tests(tests_folder: &Path, update: StoredImageUpdate) -> Self {
        Self {
            scripts_folder: tests_folder.to_path_buf(),
            named_by: UpdateNames::Image,
            update,
            drawn_images_folder: PathBuf::from(DRAWN_IMAGES_FOLDER),
        }
    }

    /// The same stored images, writing a frame unlike its stored image to `folder` when `NOTEBOOK_DRAWN_IMAGES_FOLDER`
    /// names none, in place of the folder every checkout shares.
    #[must_use]
    pub fn drawing_unlike_frames_in(self, folder: PathBuf) -> Self {
        Self {
            drawn_images_folder: folder,
            ..self
        }
    }

    /// Compares `drawn` with its stored image, or writes it as the stored image when `UPDATE_STORED_IMAGES` names
    /// this script, or the image itself among a renderer's own tests, writing a line to `lines` that names the image
    /// written. A frame of the graphics card's that matches writes a line to `lines` with how many of its pixels
    /// differ, which sets the counted pixel rule's number. A frame unlike its stored image is written to the drawn
    /// images folder, to be looked at: the folder `NOTEBOOK_DRAWN_IMAGES_FOLDER` names, such as
    /// a run's own, or else the one [`StoredImages::drawing_unlike_frames_in`] names, or else the one every run
    /// shares.
    ///
    /// # Errors
    ///
    /// When the frame differs from the stored image by more than its renderer may, when there is no stored image,
    /// when `UPDATE_STORED_IMAGES` names something that is not a script, when it names this script but the frame
    /// was drawn on the graphics card, and when an image cannot be written.
    pub fn compare(&self, drawn: DrawnImage<'_>, lines: &mut dyn Write) -> Result<(), String> {
        let stored_path = self
            .scripts_folder
            .join("stored-images")
            .join(format!("{}.png", drawn.name));
        let named = match &self.named_by {
            UpdateNames::Script(script) => self.update.names(&self.scripts_folder, script)?,
            UpdateNames::Image => self.update.names_image(drawn.name)?,
        };
        if named {
            return write_stored_image(&stored_path, drawn, lines);
        }
        let stored_png = std::fs::read(&stored_path).ok();
        let differing = stored_png
            .as_deref()
            .and_then(|stored| pngs_differing(stored, drawn.png, drawn.drawn_on));
        if let Some(differing) =
            differing.filter(|differing| *differing <= drawn.drawn_on.pixels_differing())
        {
            if drawn.drawn_on == DrawnOn::GraphicsCard {
                writeln!(
                    lines,
                    "frame like {}: {differing} of the {GRAPHICS_CARD_PIXELS_DIFFERING} pixels allowed differ by more \
                     than {COUNTED_CHANNEL_DIFFERENCE} in a channel",
                    drawn.name
                )
                .map_err(|error| format!("the count of pixels differing is not written: {error}"))?;
            }
            return Ok(());
        }
        let drawn_path = write_drawn_image(&self.drawn_images_folder, drawn)?;
        let difference = if stored_png.is_some() {
            "the last frame differs from the stored image"
        } else {
            "there is no stored image"
        };
        Err(format!(
            "{difference} {}; it is drawn at {}. Run with {}={} to store it",
            stored_path.display(),
            drawn_path.display(),
            update::UPDATE_VARIABLE,
            match &self.named_by {
                UpdateNames::Script(script) => script,
                UpdateNames::Image => drawn.name,
            }
        ))
    }
}

fn write_stored_image(
    stored_path: &Path,
    drawn: DrawnImage<'_>,
    lines: &mut dyn Write,
) -> Result<(), String> {
    if drawn.drawn_on == DrawnOn::GraphicsCard {
        return Err(format!(
            "the stored image {} is not written from this frame: a stored image is drawn on the processor, and the \
             graphics card drew this one",
            stored_path.display()
        ));
    }
    std::fs::write(stored_path, drawn.png).map_err(|error| {
        format!(
            "the stored image {} cannot be written: {error}",
            stored_path.display()
        )
    })?;
    writeln!(lines, "wrote the stored image {}", stored_path.display())
        .map_err(|error| format!("the line naming the stored image written fails: {error}"))
}

fn write_drawn_image(default_folder: &Path, drawn: DrawnImage<'_>) -> Result<PathBuf, String> {
    let drawn_folder = std::env::var_os(DRAWN_IMAGES_FOLDER_VARIABLE)
        .map_or_else(|| default_folder.to_path_buf(), PathBuf::from);
    let drawn_path = drawn_folder.join(format!("{}.png", drawn.name));
    std::fs::create_dir_all(&drawn_folder)
        .and_then(|()| std::fs::write(&drawn_path, drawn.png))
        .map_err(|error| {
            format!(
                "the drawn image {} cannot be written: {error}",
                drawn_path.display()
            )
        })?;
    Ok(drawn_path)
}

struct PngPixels {
    width: u32,
    height: u32,
    colour_type: png::ColorType,
    channels: Vec<u8>,
}

/// Whether the frame `drawn_png` matches the stored image `stored_png`, by the rule for the renderer that drew it.
///
/// They match when they have the same size and colour type, and no more than [`DrawnOn::pixels_differing`] pixels
/// differ by more than [`DrawnOn::channel_difference`] in a channel.
#[must_use]
pub fn alike(stored_png: &[u8], drawn_png: &[u8], drawn_on: DrawnOn) -> bool {
    pngs_differing(stored_png, drawn_png, drawn_on)
        .is_some_and(|differing| differing <= drawn_on.pixels_differing())
}

fn pngs_differing(stored_png: &[u8], drawn_png: &[u8], drawn_on: DrawnOn) -> Option<usize> {
    let (stored, drawn) = (pixels_of_png(stored_png)?, pixels_of_png(drawn_png)?);
    let same_shape = (stored.width, stored.height, stored.colour_type)
        == (drawn.width, drawn.height, drawn.colour_type)
        && stored.channels.len() == drawn.channels.len();
    same_shape.then(|| {
        count_pixels_differing(
            &stored.channels,
            &drawn.channels,
            stored.colour_type.samples(),
            drawn_on.channel_difference(),
        )
    })
}

/// How the pixels `drawn` compare with the pixels `stored` under the rule for the renderer that drew them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelsCompared {
    /// How many pixels differ by more than [`DrawnOn::channel_difference`] in a channel.
    pub differing: usize,
    /// Whether they match: they hold as many pixels, of which no more than [`DrawnOn::pixels_differing`] differ.
    pub alike: bool,
}

/// Compares the pixels `drawn` with the pixels `stored`, by the rule for the renderer that drew them. Both hold four
/// bytes a pixel, such as premultiplied red, green, blue and alpha.
#[must_use]
pub fn compare_pixels(stored: &[u8], drawn: &[u8], drawn_on: DrawnOn) -> PixelsCompared {
    let differing = count_pixels_differing(stored, drawn, 4, drawn_on.channel_difference());
    PixelsCompared {
        differing,
        alike: stored.len() == drawn.len() && differing <= drawn_on.pixels_differing(),
    }
}

/// Which pixels of `drawn` differ from `stored` by more than [`DrawnOn::channel_difference`] in a channel, the ones
/// [`compare_pixels`] counts, each by its number from 0, row by row from the top.
#[must_use]
pub fn places_of_pixels_differing(stored: &[u8], drawn: &[u8], drawn_on: DrawnOn) -> Vec<usize> {
    pixels_differing(stored, drawn, 4, drawn_on.channel_difference()).collect()
}

fn count_pixels_differing(
    stored: &[u8],
    drawn: &[u8],
    channels_per_pixel: usize,
    channel_difference: u8,
) -> usize {
    pixels_differing(stored, drawn, channels_per_pixel, channel_difference).count()
}

fn pixels_differing(
    stored: &[u8],
    drawn: &[u8],
    channels_per_pixel: usize,
    channel_difference: u8,
) -> impl Iterator<Item = usize> {
    let run_length = PIXELS_COMPARED_AT_ONCE * channels_per_pixel;
    stored
        .chunks(run_length)
        .zip(drawn.chunks(run_length))
        .enumerate()
        .filter(|(_, (stored, drawn))| stored != drawn)
        .flat_map(move |(run, (stored, drawn))| {
            (run * PIXELS_COMPARED_AT_ONCE..).zip(
                stored
                    .chunks(channels_per_pixel)
                    .zip(drawn.chunks(channels_per_pixel)),
            )
        })
        .filter(move |(_, (stored, drawn))| {
            stored
                .iter()
                .zip(*drawn)
                .any(|(stored, drawn)| stored.abs_diff(*drawn) > channel_difference)
        })
        .map(|(pixel, _)| pixel)
}

fn pixels_of_png(bytes: &[u8]) -> Option<PngPixels> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    Some(PngPixels {
        width: frame.width,
        height: frame.height,
        colour_type: frame.color_type,
        channels: pixels,
    })
}
