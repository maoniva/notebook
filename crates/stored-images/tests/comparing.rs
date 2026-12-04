use std::path::{Path, PathBuf};

use stored_images::{DrawnImage, DrawnOn, StoredImageUpdate, StoredImages, channels_alike};

fn grey_png(level: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the header is written");
    writer
        .write_image_data(&[level, level, level, 255, 10, 20, 30, 255])
        .expect("the pixels are written");
    writer.finish().expect("the image is finished");
    bytes
}

struct ScriptsFolder {
    path: PathBuf,
}

impl ScriptsFolder {
    fn new(test: &str) -> Self {
        let path = Path::new("/var/tmp/notebook-rust/tests/stored-images")
            .join(format!("{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("stored-images")).expect("the folder is made");
        std::fs::write(path.join("drawing.script"), "").expect("the script is written");
        std::fs::write(path.join("stored-images/grey.png"), grey_png(100))
            .expect("the stored image is written");
        Self { path }
    }

    fn images(&self, update: Option<&str>) -> StoredImages {
        StoredImages::of_script(
            &self.path.join("drawing.script"),
            StoredImageUpdate::from_variable(update),
        )
    }
}

impl Drop for ScriptsFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn compared(images: &StoredImages, level: u8, drawn_on: DrawnOn) -> (Result<(), String>, String) {
    let png = grey_png(level);
    let mut lines = Vec::new();
    let result = images.compare(
        DrawnImage {
            name: "grey",
            png: &png,
            drawn_on,
        },
        &mut lines,
    );
    (
        result,
        String::from_utf8(lines).expect("the lines are text"),
    )
}

#[test]
fn a_frame_drawn_on_the_processor_matches_its_stored_image_only_exactly() {
    let folder = ScriptsFolder::new("processor");
    let images = folder.images(None);

    assert_eq!(compared(&images, 100, DrawnOn::Processor).0, Ok(()));
    assert!(compared(&images, 101, DrawnOn::Processor).0.is_err());
}

#[test]
fn a_frame_drawn_on_the_graphics_card_may_differ_by_four_in_a_channel() {
    let folder = ScriptsFolder::new("graphics-card");
    let images = folder.images(None);

    assert_eq!(compared(&images, 104, DrawnOn::GraphicsCard).0, Ok(()));
    assert_eq!(compared(&images, 96, DrawnOn::GraphicsCard).0, Ok(()));
    assert!(
        compared(&images, 105, DrawnOn::GraphicsCard).0.is_err_and(
            |failure| failure.starts_with("the last frame differs from the stored image")
        )
    );
}

#[test]
fn a_named_script_writes_its_stored_image_and_prints_a_line_naming_it() {
    let folder = ScriptsFolder::new("written");
    let images = folder.images(Some("drawing"));

    let (result, lines) = compared(&images, 200, DrawnOn::Processor);

    assert_eq!(result, Ok(()));
    assert_eq!(
        lines,
        format!(
            "wrote the stored image {}\n",
            folder.path.join("stored-images/grey.png").display()
        )
    );
    assert_eq!(
        std::fs::read(folder.path.join("stored-images/grey.png")).expect("the image is read"),
        grey_png(200)
    );
}

#[test]
fn a_stored_image_is_never_written_from_a_frame_the_graphics_card_drew() {
    let folder = ScriptsFolder::new("graphics-card-written");
    let images = folder.images(Some("drawing"));

    let (result, lines) = compared(&images, 200, DrawnOn::GraphicsCard);

    assert_eq!(
        result,
        Err(format!(
            "the stored image {} is not written from this frame: a stored image is drawn on the processor, and the \
             graphics card drew this one",
            folder.path.join("stored-images/grey.png").display()
        ))
    );
    assert_eq!(lines, "");
    assert_eq!(
        std::fs::read(folder.path.join("stored-images/grey.png")).expect("the image is read"),
        grey_png(100)
    );
}

#[test]
fn an_update_that_names_nothing_is_refused() {
    let folder = ScriptsFolder::new("names-nothing");
    let images = folder.images(Some(" , "));

    assert_eq!(
        compared(&images, 100, DrawnOn::Processor).0,
        Err(
            "UPDATE_STORED_IMAGES= ,  is refused: it names the scripts whose stored images to write, such as \
             UPDATE_STORED_IMAGES=toolbar-shadow,toolbar-bold, and it names none"
                .to_owned()
        )
    );
}

#[test]
fn the_rule_s_number_is_printed_for_tools_outside_rust() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_graphics-card-channel-difference"))
        .output()
        .expect("the program runs");

    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4\n");
}

#[test]
fn channels_drawn_on_the_graphics_card_are_alike_within_four_and_only_when_as_many() {
    let stored = [100, 100, 100, 255, 10, 20, 30, 255];
    assert!(channels_alike(
        &stored,
        &[104, 96, 100, 255, 10, 20, 30, 255],
        DrawnOn::GraphicsCard
    ));
    assert!(!channels_alike(
        &stored,
        &[105, 100, 100, 255, 10, 20, 30, 255],
        DrawnOn::GraphicsCard
    ));
    assert!(!channels_alike(
        &stored,
        &[100, 100, 100, 255],
        DrawnOn::GraphicsCard
    ));
}
