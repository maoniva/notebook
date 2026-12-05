use std::path::PathBuf;

use drawing_skia::Image;
use stored_images::{DrawnImage, DrawnOn, StoredImageUpdate, StoredImages};

pub fn assert_matches_stored_image(image: &Image, name: &str) {
    let images = StoredImages::of_renderer_tests(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"),
        StoredImageUpdate::from_environment(),
    );
    let png = image.clone().into_png();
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
