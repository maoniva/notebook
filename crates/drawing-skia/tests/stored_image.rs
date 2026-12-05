use std::path::PathBuf;

use drawing_skia::Image;
use stored_images::{DrawnImage, DrawnOn, StoredImageUpdate, StoredImages};

fn png_of(image: &Image) -> Vec<u8> {
    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut png_bytes,
        u32::from(image.width()),
        u32::from(image.height()),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&unpremultiplied(image)).unwrap();
    writer.finish().unwrap();
    png_bytes
}

fn unpremultiplied(image: &Image) -> Vec<u8> {
    image
        .premultiplied_rgba()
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

pub fn assert_matches_stored_image(image: &Image, name: &str) {
    let images = StoredImages::of_renderer_tests(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"),
        StoredImageUpdate::from_environment(),
    );
    let png = png_of(image);
    let compared = images.compare(
        DrawnImage {
            name,
            png: &png,
            drawn_on: DrawnOn::Processor,
        },
        &mut std::io::stdout(),
    );
    if let Err(failure) = compared {
        panic!("{failure}");
    }
}
