use std::path::PathBuf;

use drawing_vello::Image;

const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";

fn stored_image_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/stored-images/{name}.png"))
}

fn read_png(bytes: &[u8]) -> (u32, u32, png::ColorType, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(frame.buffer_size());
    (frame.width, frame.height, frame.color_type, pixels)
}

pub fn assert_matches_stored_image(image: Image, name: &str) {
    let path = stored_image_path(name);
    let drawn_png = image.into_png();
    if std::env::var_os(UPDATE_VARIABLE).is_some() {
        std::fs::write(&path, &drawn_png).unwrap();
        return;
    }
    let stored_png = std::fs::read(&path).unwrap_or_default();
    let matches = !stored_png.is_empty() && read_png(&stored_png) == read_png(&drawn_png);
    if !matches {
        let drawn_folder = PathBuf::from("/var/tmp/notebook-rust/drawn-images");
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
