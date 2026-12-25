use std::path::{Path, PathBuf};

use stored_images::{
    DrawnImage, DrawnOn, PixelsCompared, StoredImageUpdate, StoredImages, alike, compare_pixels,
    places_of_pixels_differing,
};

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
fn a_frame_drawn_on_the_graphics_card_may_differ_by_four_in_every_channel_of_every_pixel() {
    let folder = ScriptsFolder::new("graphics-card");
    let images = folder.images(None);

    assert_eq!(compared(&images, 104, DrawnOn::GraphicsCard).0, Ok(()));
    assert_eq!(compared(&images, 96, DrawnOn::GraphicsCard).0, Ok(()));
}

fn row_png(levels: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let width = u32::try_from(levels.len()).expect("the row is narrow");
    let mut encoder = png::Encoder::new(&mut bytes, width, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the header is written");
    let pixels: Vec<u8> = levels
        .iter()
        .flat_map(|&level| [level, level, level, 255])
        .collect();
    writer
        .write_image_data(&pixels)
        .expect("the pixels are written");
    writer.finish().expect("the image is finished");
    bytes
}

fn row_with_pixels_changed(changed: usize) -> Vec<u8> {
    let mut levels = vec![100; 2000];
    for level in &mut levels[..changed] {
        *level = 230;
    }
    row_png(&levels)
}

#[test]
fn a_frame_drawn_on_the_graphics_card_may_have_as_many_as_the_counted_pixels_differ_by_any_amount()
{
    let stored = row_with_pixels_changed(0);

    assert!(alike(
        &stored,
        &row_with_pixels_changed(995),
        DrawnOn::GraphicsCard
    ));
    assert!(!alike(
        &stored,
        &row_with_pixels_changed(996),
        DrawnOn::GraphicsCard
    ));
    assert!(!alike(
        &stored,
        &row_with_pixels_changed(1),
        DrawnOn::Processor
    ));
}

#[test]
fn a_pixel_counts_when_a_channel_differs_by_more_than_four() {
    let stored = [100, 100, 100, 255, 10, 20, 30, 255, 0, 0, 0, 0];

    assert_eq!(
        compare_pixels(
            &stored,
            &[104, 96, 100, 255, 10, 20, 30, 255, 0, 0, 0, 4],
            DrawnOn::GraphicsCard
        ),
        PixelsCompared {
            differing: 0,
            alike: true
        }
    );
    assert_eq!(
        compare_pixels(
            &stored,
            &[105, 100, 100, 255, 10, 20, 30, 255, 0, 0, 0, 5],
            DrawnOn::GraphicsCard
        ),
        PixelsCompared {
            differing: 2,
            alike: true
        }
    );
}

#[test]
fn pixels_drawn_on_the_processor_are_alike_only_when_none_differs() {
    assert_eq!(
        compare_pixels(
            &[100, 100, 100, 255],
            &[101, 100, 100, 255],
            DrawnOn::Processor
        ),
        PixelsCompared {
            differing: 1,
            alike: false
        }
    );
}

#[test]
fn pixels_drawn_on_the_graphics_card_are_alike_only_when_as_many() {
    let stored = [100, 100, 100, 255, 10, 20, 30, 255];

    assert_eq!(
        compare_pixels(
            &stored,
            &[230, 0, 100, 255, 10, 20, 30, 255],
            DrawnOn::GraphicsCard
        ),
        PixelsCompared {
            differing: 1,
            alike: true
        }
    );
    assert_eq!(
        compare_pixels(&stored, &[100, 100, 100, 255], DrawnOn::GraphicsCard),
        PixelsCompared {
            differing: 0,
            alike: false
        }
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
fn the_counted_pixel_rule_is_printed_for_tools_outside_rust() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_graphics-card-pixel-rule"))
        .output()
        .expect("the program runs");

    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4 995\n");
}

#[test]
fn a_frame_drawn_on_the_graphics_card_that_matches_says_how_many_pixels_differ() {
    let folder = ScriptsFolder::new("graphics-card-count");
    let images = folder.images(None);

    assert_eq!(
        compared(&images, 110, DrawnOn::GraphicsCard),
        (
            Ok(()),
            "frame like grey: 1 of the 995 pixels allowed differ by more than 4 in a channel\n"
                .to_owned()
        )
    );
    assert_eq!(
        compared(&images, 100, DrawnOn::Processor),
        (Ok(()), String::new())
    );
}

#[test]
fn the_places_of_pixels_differing_are_numbered_row_by_row_and_leave_out_what_the_rule_allows() {
    let stored = [100; 4 * 200];
    let mut drawn = stored;
    drawn[4 * 3] = 105;
    drawn[4 * 70 + 1] = 104;
    drawn[4 * 199 + 3] = 90;

    assert_eq!(
        places_of_pixels_differing(&stored, &drawn, DrawnOn::GraphicsCard),
        [3, 199]
    );
    assert_eq!(
        places_of_pixels_differing(&stored, &drawn, DrawnOn::Processor),
        [3, 70, 199]
    );
}
