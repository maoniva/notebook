use std::path::PathBuf;

use drawing_skia::Image;

const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";

fn stored_image_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/stored-images/{name}.png"))
}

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

fn read_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(frame.buffer_size());
    (frame.width, frame.height, pixels)
}

pub fn assert_matches_stored_image(image: &Image, name: &str) {
    let path = stored_image_path(name);
    let drawn_png = png_of(image);
    if std::env::var_os(UPDATE_VARIABLE).is_some() {
        std::fs::write(&path, &drawn_png).unwrap();
        return;
    }
    let stored_png = std::fs::read(&path).unwrap_or_default();
    let matches = !stored_png.is_empty() && read_png(&stored_png) == read_png(&drawn_png);
    if !matches {
        let drawn_folder = PathBuf::from("/var/tmp/notebook-rust/drawn-images/drawing-skia");
        std::fs::create_dir_all(&drawn_folder).unwrap();
        let drawn_path = drawn_folder.join(format!("{name}.png"));
        std::fs::write(&drawn_path, &drawn_png).unwrap();
        panic!(
            "the drawn image differs from {}; it is at {}. Run with {UPDATE_VARIABLE}=1 to store it",
            path.display(),
            drawn_path.display()
        );
    }
}
