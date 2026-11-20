use std::path::{Path, PathBuf};

use drawing_vello::Image;

const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";
const DRAWN_IMAGES_FOLDER: &str = "/var/tmp/notebook-rust/drawn-images";

/// Compares `image` with the stored image `name` in `folder`, allowing `channel_difference` in any channel of any
/// pixel, or stores it there when `UPDATE_STORED_IMAGES` is set. An image that differs is written to the drawn
/// images folder, to be looked at.
pub fn compare_with_stored_image(
    image: Image,
    folder: &Path,
    name: &str,
    channel_difference: u8,
) -> Result<(), String> {
    let stored_path = folder.join(format!("{name}.png"));
    let drawn_png = image.into_png();
    if std::env::var_os(UPDATE_VARIABLE).is_some() {
        return std::fs::write(&stored_path, &drawn_png).map_err(|error| {
            format!(
                "the stored image {} cannot be written: {error}",
                stored_path.display()
            )
        });
    }
    let stored_png = std::fs::read(&stored_path).ok();
    let stored_pixels = stored_png.as_deref().and_then(pixels_of_png);
    if let (Some(stored), Some(drawn)) = (&stored_pixels, &pixels_of_png(&drawn_png))
        && within(stored, drawn, channel_difference)
    {
        return Ok(());
    }
    let drawn_path = PathBuf::from(DRAWN_IMAGES_FOLDER).join(format!("{name}.png"));
    std::fs::create_dir_all(DRAWN_IMAGES_FOLDER)
        .and_then(|()| std::fs::write(&drawn_path, &drawn_png))
        .map_err(|error| {
            format!(
                "the drawn image {} cannot be written: {error}",
                drawn_path.display()
            )
        })?;
    let difference = if stored_png.is_some() {
        "the last frame differs from the stored image"
    } else {
        "there is no stored image"
    };
    Err(format!(
        "{difference} {}; it is drawn at {}. Run with {UPDATE_VARIABLE}=1 to store it",
        stored_path.display(),
        drawn_path.display()
    ))
}

type PngPixels = (u32, u32, png::ColorType, Vec<u8>);

fn within(stored: &PngPixels, drawn: &PngPixels, channel_difference: u8) -> bool {
    stored.0 == drawn.0
        && stored.1 == drawn.1
        && stored.2 == drawn.2
        && stored
            .3
            .iter()
            .zip(&drawn.3)
            .all(|(stored, drawn)| stored.abs_diff(*drawn) <= channel_difference)
        && stored.3.len() == drawn.3.len()
}

fn pixels_of_png(bytes: &[u8]) -> Option<PngPixels> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    Some((frame.width, frame.height, frame.color_type, pixels))
}
