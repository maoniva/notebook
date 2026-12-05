use std::path::{Path, PathBuf};

use drawing::{
    Colour, DisplayItem, DisplayList, FontData, FrameRenderer, FrameSize, Glyph, GlyphRun, PathStep,
};
use drawing_skia::{CardChoice, GraphicsCardRenderer, RendererPreparation};
use geometry::{Point, Rect, Scale, Scaling, Size};

use crate::every_kind_of_item::{EVERY_KIND_OF_ITEM_SIZE, every_kind_of_item, fonts};

fn emptied_folder(name: &str) -> PathBuf {
    let folder = Path::new("/var/tmp/notebook-rust/tests/drawing-skia/kept-pipelines")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn launch(choice: CardChoice, pipeline_folder: &Path) -> GraphicsCardRenderer {
    let mut renderer = RendererPreparation::start(choice, Some(pipeline_folder.to_owned()))
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(EVERY_KIND_OF_ITEM_SIZE);
    renderer
        .draw_frame(&every_kind_of_item(&fonts()), Scale(1.0), &mut surface)
        .unwrap();
    renderer
}

fn files_in(folder: &Path) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

fn check_pipelines_are_kept(choice: CardChoice, name: &str) {
    let folder = emptied_folder(name);

    let mut first_launch = launch(choice, &folder);
    assert_eq!(first_launch.kept_pipelines_read(), 0, "{name}");
    first_launch.keep_pipelines();
    drop(first_launch);
    let kept = files_in(&folder);
    assert!(
        kept > 0,
        "{name}: no pipeline was kept in {}",
        folder.display()
    );

    let next_launch = launch(choice, &folder);
    println!(
        "{name}: {kept} kept pipelines written on the first launch, {} read on the next",
        next_launch.kept_pipelines_read()
    );
    assert!(
        next_launch.kept_pipelines_read() > 0,
        "{name}: no kept pipeline was read"
    );
    drop(next_launch);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn pipelines_kept_on_one_launch_are_read_on_the_next_on_the_graphics_card_and_its_software_driver()
{
    check_pipelines_are_kept(CardChoice::GraphicsCard, "graphics-card");
    check_pipelines_are_kept(CardChoice::SoftwareDriver, "software-driver");
}

#[test]
fn kept_pipelines_whose_files_are_damaged_are_compiled_again() {
    let folder = emptied_folder("damaged");
    let mut first_launch = launch(CardChoice::SoftwareDriver, &folder);
    first_launch.keep_pipelines();
    drop(first_launch);
    for entry in std::fs::read_dir(&folder).unwrap() {
        let mut damaged = vec![0xff_u8; 8];
        damaged.extend_from_slice(b"not a pipeline");
        std::fs::write(entry.unwrap().path(), damaged).unwrap();
    }

    let next_launch = launch(CardChoice::SoftwareDriver, &folder);

    assert_eq!(next_launch.kept_pipelines_read(), 0);
    drop(next_launch);
    std::fs::remove_dir_all(&folder).unwrap();
}

const INK: Colour = Colour::opaque(30, 30, 40);
const CLIPPED_FRAME_SIZE: FrameSize = FrameSize {
    width: 320,
    height: 240,
};

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn text(font: &FontData, x: f32, y: f32) -> DisplayItem {
    DisplayItem::GlyphRun(GlyphRun {
        font: font.clone(),
        font_size: 15.0,
        normalized_coords: Vec::new(),
        colour: INK,
        origin: Point::new(x, y),
        glyphs: (1..=12_u16)
            .map(|id| Glyph {
                id: u32::from(id),
                place: Point::new(9.5 * f32::from(id), 0.0),
            })
            .collect(),
        label: None,
    })
}

fn rows_crossing_the_edges(fonts: &[FontData]) -> DisplayList {
    let mut rows = DisplayList::new();
    rows.push(DisplayItem::FillRect {
        rect: rect(0.0, 12.0, 260.0, 20.0),
        colour: INK,
    });
    rows.push(DisplayItem::FillRoundedRect {
        rect: rect(16.0, 160.0, 120.0, 24.0),
        corner_radius: 6.0,
        colour: INK,
    });
    rows.push(DisplayItem::FillRectFadingDown {
        rect: rect(0.0, 170.0, 260.0, 12.0),
        colour: INK,
    });
    rows.push(DisplayItem::StrokePath {
        path: drawing::Path::new(vec![
            PathStep::MoveTo(Point::new(4.0, 60.0)),
            PathStep::LineTo(Point::new(120.0, 60.0)),
            PathStep::CubicTo(
                Point::new(160.0, 60.0),
                Point::new(200.0, 80.0),
                Point::new(250.0, 100.0),
            ),
        ]),
        width: 2.0,
        colour: INK,
    });
    for (font, line_offset) in fonts.iter().zip([0.0, 10.0, 20.0, 30.0, 40.0]) {
        rows.push(text(font, 4.0, 26.0 + line_offset));
        rows.push(text(font, 120.0, 178.0 + line_offset));
    }
    rows
}

fn clipped_frame(fonts: &[FontData]) -> DisplayList {
    let mut faded = DisplayList::new();
    faded.push(DisplayItem::Faded {
        opacity: 140,
        items: rows_crossing_the_edges(fonts),
    });
    let mut rounded = DisplayList::new();
    rounded.push(DisplayItem::Clip {
        rect: rect(30.5, 40.25, 150.0, 100.0),
        corner_radius: 8.0,
        items: faded.clone(),
    });
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(100.0, 100.0), 0.93),
        items: faded.clone(),
    });
    let mut frame = DisplayList::new();
    for items in [rows_crossing_the_edges(fonts), faded, rounded, scaled] {
        frame.push(DisplayItem::Clip {
            rect: rect(10.5, 20.25, 200.0, 150.5),
            corner_radius: 0.0,
            items,
        });
    }
    frame
}

#[test]
fn a_frame_warmed_up_for_draws_with_no_pipeline_compiled_after_the_warm_up() {
    let folder = emptied_folder("warmed-up");
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, Some(folder.clone()))
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let frame = clipped_frame(&fonts());
    renderer.warm_up(&frame, Scale(2.0), &surface).unwrap();
    renderer.keep_pipelines();
    let after_the_warm_up = files_in(&folder);

    let compiled_by_the_warm_up = renderer.take_compiled_programs();
    renderer
        .draw_frame(&frame, Scale(2.0), &mut surface)
        .unwrap();
    renderer.keep_pipelines();

    assert_eq!(files_in(&folder), after_the_warm_up);
    assert_eq!(renderer.take_compiled_programs(), Vec::<String>::new());
    assert!(
        compiled_by_the_warm_up.contains(&"BitmapText + Blend + Rect + Porter Duff".to_owned()),
        "{compiled_by_the_warm_up:#?}"
    );
    drop(renderer);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_pipeline_that_cannot_be_written_says_why() {
    let folder = emptied_folder("not-a-folder");
    std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
    std::fs::write(&folder, b"a file where the folder would be").unwrap();

    let launched = launch(CardChoice::SoftwareDriver, &folder);
    let not_kept = launched.take_pipelines_not_kept();

    std::fs::remove_file(&folder).unwrap();
    assert!(!not_kept.is_empty(), "no pipeline was compiled");
    assert!(
        not_kept
            .iter()
            .all(|why| why.ends_with("is not written: File exists (os error 17)")),
        "{not_kept:?}"
    );
    assert_eq!(launched.take_pipelines_not_kept(), Vec::<String>::new());
}
