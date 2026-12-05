use std::path::PathBuf;

use drawing_skia::Image;
use stored_images::{DrawnImage, DrawnOn, StoredImageUpdate, StoredImages};

pub fn assert_matches_stored_image(image: &Image, name: &str) {
    assert_drawn_on_matches_stored_image(image, name, DrawnOn::Processor);
}

pub fn assert_drawn_on_matches_stored_image(image: &Image, name: &str, drawn_on: DrawnOn) {
    let images = StoredImages::of_renderer_tests(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"),
        StoredImageUpdate::from_environment(),
    );
    let png = image.clone().into_png();
    let compared = images.compare(
        DrawnImage {
            name,
            png: &png,
            drawn_on,
        },
        &mut std::io::stdout(),
    );
    if let Err(failure) = compared {
        panic!("{failure}");
    }
}
