use std::path::{Path, PathBuf};

use stored_images::{DrawnImage, DrawnOn, StoredImageUpdate, StoredImages};

fn grey_png(level: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the header is written");
    writer
        .write_image_data(&[level, level, level, 255])
        .expect("the pixels are written");
    writer.finish().expect("the image is finished");
    bytes
}

struct TestsFolder {
    path: PathBuf,
}

impl TestsFolder {
    fn new(test: &str) -> Self {
        let path = Path::new("/var/tmp/notebook-rust/tests/stored-images-of-renderer-tests")
            .join(format!("{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("stored-images")).expect("the folder is made");
        for name in ["paragraph", "emoji"] {
            std::fs::write(
                path.join(format!("stored-images/{name}.png")),
                grey_png(100),
            )
            .expect("the stored image is written");
        }
        Self { path }
    }

    fn images(&self, update: Option<&str>) -> StoredImages {
        StoredImages::of_renderer_tests(&self.path, StoredImageUpdate::from_variable(update))
            .drawing_unlike_frames_in(self.path.join("drawn"))
    }

    fn stored(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path.join(format!("stored-images/{name}.png")))
            .expect("the image is read")
    }
}

impl Drop for TestsFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn compared(images: &StoredImages, name: &str, level: u8) -> Result<(), String> {
    let png = grey_png(level);
    images.compare(
        DrawnImage {
            name,
            png: &png,
            drawn_on: DrawnOn::Processor,
        },
        &mut Vec::new(),
    )
}

#[test]
fn a_renderer_tests_image_is_compared_with_the_stored_image_of_its_name() {
    let folder = TestsFolder::new("compared");
    let images = folder.images(None);
    assert_eq!(compared(&images, "paragraph", 100), Ok(()));
    assert!(compared(&images, "paragraph", 101).is_err());
}

#[test]
fn an_update_writes_only_the_renderer_tests_images_it_names() {
    let folder = TestsFolder::new("written");
    let images = folder.images(Some("paragraph"));
    assert_eq!(compared(&images, "paragraph", 200), Ok(()));
    assert!(compared(&images, "emoji", 200).is_err());
    assert_eq!(folder.stored("paragraph"), grey_png(200));
    assert_eq!(folder.stored("emoji"), grey_png(100));
}

#[test]
fn an_update_that_names_no_image_is_refused() {
    let folder = TestsFolder::new("names-nothing");
    let images = folder.images(Some(" , "));
    assert_eq!(
        compared(&images, "paragraph", 100),
        Err(
            "UPDATE_STORED_IMAGES= ,  is refused: it names the stored images to write, such as \
             UPDATE_STORED_IMAGES=paragraph,emoji, and it names none"
                .to_owned()
        )
    );
}
