use std::path::{Path, PathBuf};

use drawing_vello::Image;

const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";
const DRAWN_IMAGES_FOLDER: &str = "/var/tmp/notebook-rust/drawn-images";
const DRAWN_IMAGES_FOLDER_VARIABLE: &str = "NOTEBOOK_DRAWN_IMAGES_FOLDER";

/// Compares `image` with the stored image `name` in `folder`, or stores it there when `UPDATE_STORED_IMAGES` is
/// set. Each channel of each pixel may differ from the stored one by `channel_tolerance`, the most a host's renderer
/// may differ from the processor renderer the stored images were drawn with. An image that differs by more is
/// written to the drawn images folder, to be looked at: the folder `NOTEBOOK_DRAWN_IMAGES_FOLDER` names, such as a
/// run's own, or else the one every run shares.
pub fn compare_with_stored_image(
    image: Image,
    folder: &Path,
    name: &str,
    channel_tolerance: u8,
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
    if let (Some(stored), Some(drawn)) = (stored_pixels, pixels_of_png(&drawn_png))
        && alike(&stored, &drawn, channel_tolerance)
    {
        return Ok(());
    }
    let drawn_folder = std::env::var_os(DRAWN_IMAGES_FOLDER_VARIABLE)
        .map_or_else(|| PathBuf::from(DRAWN_IMAGES_FOLDER), PathBuf::from);
    let drawn_path = drawn_folder.join(format!("{name}.png"));
    std::fs::create_dir_all(&drawn_folder)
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

fn alike(stored: &PngPixels, drawn: &PngPixels, channel_tolerance: u8) -> bool {
    let (stored_width, stored_height, stored_colour, stored_channels) = stored;
    let (drawn_width, drawn_height, drawn_colour, drawn_channels) = drawn;
    (stored_width, stored_height, stored_colour) == (drawn_width, drawn_height, drawn_colour)
        && stored_channels.len() == drawn_channels.len()
        && stored_channels
            .iter()
            .zip(drawn_channels)
            .all(|(stored, drawn)| stored.abs_diff(*drawn) <= channel_tolerance)
}

fn pixels_of_png(bytes: &[u8]) -> Option<PngPixels> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    Some((frame.width, frame.height, frame.color_type, pixels))
}
