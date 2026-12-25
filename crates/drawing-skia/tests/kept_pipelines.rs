mod kept_images;
mod moved_draws;

use std::path::{Path, PathBuf};

use drawing::{
    Colour, DisplayItem, DisplayList, FontData, FrameRenderer, FrameSize, Glyph, GlyphRun, Group,
    PathStep,
};
use drawing_skia::{
    CardChoice, CompiledProgram, GraphicsCardRenderer, ProgramsInMemory, ProgramsInMemoryBound,
    ProgramsKeptInMemory, RendererPreparation,
};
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

fn names_of(programs: &[CompiledProgram]) -> Vec<&str> {
    programs
        .iter()
        .map(|program| program.name.as_str())
        .collect()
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
    faded.push(DisplayItem::Group(
        Group::new(rows_crossing_the_edges(fonts)).faded(140),
    ));
    let mut rounded = DisplayList::new();
    rounded.push(DisplayItem::Clip {
        rect: rect(30.5, 40.25, 150.0, 100.0),
        corner_radius: 8.0,
        items: faded.clone(),
    });
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Group(
        Group::new(faded.clone()).scaled(Scaling::new(Point::new(100.0, 100.0), 0.93)),
    ));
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
    assert_eq!(renderer.take_compiled_programs(), Vec::new());
    assert!(
        names_of(&compiled_by_the_warm_up).contains(&"BitmapText + Porter Duff"),
        "{compiled_by_the_warm_up:#?}"
    );
    drop(renderer);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_warm_up_with_draws_whole_also_readies_them_cut_by_a_clip_on_whole_pixels() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let rows = rows_crossing_the_edges(&fonts());
    renderer.warm_up(&rows, Scale(2.0), &surface).unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(40.0, 40.0, 100.0, 140.0),
        corner_radius: 0.0,
        items: rows.clone(),
    });

    renderer.draw_frame(&cut, Scale(2.0), &mut surface).unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

#[test]
fn a_warm_up_with_draws_whole_also_readies_them_cut_by_a_clip_between_device_pixels() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let rows = rows_crossing_the_edges(&fonts());
    renderer.warm_up(&rows, Scale(2.0), &surface).unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(40.3, 40.15, 100.45, 139.7),
        corner_radius: 0.0,
        items: rows,
    });

    renderer.draw_frame(&cut, Scale(2.0), &mut surface).unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

fn rects_on_whole_pixels(count: u16) -> DisplayList {
    let mut rects = DisplayList::new();
    for row in 0..count {
        rects.push(DisplayItem::FillRect {
            rect: rect(4.0, 30.0f32.mul_add(f32::from(row), 4.0), 100.0, 20.0),
            colour: INK,
        });
    }
    rects
}

#[test]
fn a_warm_up_with_draws_batched_also_readies_each_drawn_alone() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .warm_up(&rects_on_whole_pixels(5), Scale(1.0), &surface)
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();

    renderer
        .draw_frame(&rects_on_whole_pixels(1), Scale(1.0), &mut surface)
        .unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

#[test]
fn a_warm_up_readies_each_kind_of_draw_cut_by_a_clip_wherever_it_lies() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let mut corner_line = DisplayList::new();
    corner_line.push(DisplayItem::StrokePath {
        path: drawing::Path::new(vec![
            PathStep::MoveTo(Point::new(4.0, 10.0)),
            PathStep::LineTo(Point::new(40.0, 10.0)),
        ]),
        width: 1.0,
        colour: INK,
    });
    renderer
        .warm_up(&corner_line, Scale(1.0), &surface)
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(0.0, 0.0, 20.0, 40.0),
        corner_radius: 0.0,
        items: corner_line,
    });

    renderer.draw_frame(&cut, Scale(1.0), &mut surface).unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

fn filled_curve_at(left: f32, top: f32) -> DisplayItem {
    DisplayItem::FillPath {
        path: drawing::Path::new(vec![
            PathStep::MoveTo(Point::new(left, top)),
            PathStep::LineTo(Point::new(left + 90.0, top)),
            PathStep::CubicTo(
                Point::new(left + 98.0, top),
                Point::new(left + 100.0, top + 2.0),
                Point::new(left + 100.0, top + 10.0),
            ),
            PathStep::LineTo(Point::new(left + 100.0, top + 50.0)),
            PathStep::LineTo(Point::new(left, top + 50.0)),
        ]),
        colour: INK,
    }
}

#[test]
fn a_warm_up_with_a_filled_path_readies_it_elsewhere_and_cut_by_a_clip() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let mut filled = DisplayList::new();
    filled.push(filled_curve_at(12.0, 20.0));
    renderer.warm_up(&filled, Scale(1.0), &surface).unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    let mut items = DisplayList::new();
    items.push(filled_curve_at(30.0, 60.5));
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(0.0, 0.0, 60.0, 90.0),
        corner_radius: 0.0,
        items: items.clone(),
    });

    renderer
        .draw_frame(&items, Scale(1.0), &mut surface)
        .unwrap();
    renderer.draw_frame(&cut, Scale(1.0), &mut surface).unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

fn inside_a_rounded_clip(clip: Rect, items: DisplayList) -> DisplayList {
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::Clip {
        rect: clip,
        corner_radius: 18.0,
        items,
    });
    clipped
}

#[test]
fn a_warm_up_readies_each_kind_of_draw_inside_a_rounded_clip_wherever_a_corner_of_the_clip_crosses_it()
 {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let rows = rows_crossing_the_edges(&fonts());
    renderer
        .warm_up(
            &inside_a_rounded_clip(rect(-40.0, -40.0, 400.0, 320.0), rows.clone()),
            Scale(2.0),
            &surface,
        )
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();

    for corner_at in [Point::new(60.0, 50.0), Point::new(150.0, 165.0)] {
        let crossing = rect(corner_at.x, corner_at.y, 400.0, 320.0);
        renderer
            .draw_frame(
                &inside_a_rounded_clip(crossing, rows.clone()),
                Scale(2.0),
                &mut surface,
            )
            .unwrap();
    }

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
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

#[test]
fn a_renderer_naming_its_programs_names_each_it_compiles_and_keeps_none() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);

    renderer
        .draw_frame(&clipped_frame(&fonts()), Scale(2.0), &mut surface)
        .unwrap();
    renderer.keep_pipelines();

    let named = renderer.take_compiled_programs();
    assert!(renderer.names_compiled_programs());
    assert!(
        names_of(&named).contains(&"BitmapText + Porter Duff"),
        "{named:#?}"
    );
    assert_eq!(renderer.take_pipelines_not_kept(), Vec::<String>::new());
}

fn stroked_curve() -> DisplayList {
    let mut curve = DisplayList::new();
    curve.push(DisplayItem::StrokePath {
        path: drawing::Path::new(vec![
            PathStep::MoveTo(Point::new(4.0, 60.0)),
            PathStep::CubicTo(
                Point::new(160.0, 60.0),
                Point::new(200.0, 80.0),
                Point::new(250.0, 100.0),
            ),
        ]),
        width: 2.0,
        colour: INK,
    });
    curve
}

#[test]
fn a_program_built_again_for_a_scissor_keeps_the_key_it_was_first_built_with() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(40.0, 40.0, 100.0, 140.0),
        corner_radius: 0.0,
        items: stroked_curve(),
    });

    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();
    let whole = renderer.take_compiled_programs();
    renderer.draw_frame(&cut, Scale(1.0), &mut surface).unwrap();

    let curves = |programs: Vec<CompiledProgram>| -> Vec<CompiledProgram> {
        programs
            .into_iter()
            .filter(|program| program.name == "DrawAtlasPathShader + Porter Duff")
            .collect()
    };
    let whole = curves(whole);
    assert_eq!(whole.len(), 1);
    assert_eq!(curves(renderer.take_compiled_programs()), whole);
}

fn curve_cut_by_a_scissor() -> DisplayList {
    let mut cut = DisplayList::new();
    cut.push(DisplayItem::Clip {
        rect: rect(40.0, 40.0, 100.0, 140.0),
        corner_radius: 0.0,
        items: stroked_curve(),
    });
    cut
}

fn keeping_in_memory(within: ProgramsInMemoryBound) -> GraphicsCardRenderer {
    RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .keeping_programs_in_memory_within(within)
        .finish()
        .unwrap()
}

#[test]
fn a_program_kept_in_memory_is_built_again_for_a_scissor_without_compiling() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .for_warm_up()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();
    let whole = renderer.take_compiled_programs();
    let built_while_drawing_whole = renderer.take_programs_built_from_memory();

    renderer
        .draw_frame(&curve_cut_by_a_scissor(), Scale(1.0), &mut surface)
        .unwrap();

    assert_eq!(
        names_of(&whole),
        [
            "tessellate_MiddleOutShader + Disable Color",
            "QuadPerEdgeAAGeometryProcessor + Porter Duff",
            "DrawAtlasPathShader + Porter Duff"
        ]
    );
    assert_eq!(renderer.take_compiled_programs(), Vec::new());
    assert_eq!(
        renderer.programs_in_memory(),
        ProgramsInMemory {
            kept: 3,
            bytes: 15_356,
            read: 1
        }
    );
    assert_eq!(
        built_while_drawing_whole.map(|built| built.to_string()),
        Some("count=0 kept=3 bytes=15356".to_owned())
    );
    assert_eq!(
        renderer
            .take_programs_built_from_memory()
            .map(|built| built.to_string()),
        Some("count=1 kept=3 bytes=15356".to_owned())
    );
    assert_eq!(renderer.take_programs_built_from_memory(), None);
}

#[test]
fn a_frame_drawn_with_programs_built_from_memory_has_the_pixels_of_one_compiled_afresh() {
    let mut from_memory = keeping_in_memory(ProgramsInMemoryBound::FOR_WARM_UP);
    let mut afresh = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .finish()
        .unwrap();
    let mut from_memory_surface = from_memory.off_screen_surface(CLIPPED_FRAME_SIZE);
    let mut afresh_surface = afresh.off_screen_surface(CLIPPED_FRAME_SIZE);
    from_memory
        .draw_frame(&stroked_curve(), Scale(1.0), &mut from_memory_surface)
        .unwrap();

    from_memory
        .draw_frame(
            &curve_cut_by_a_scissor(),
            Scale(1.0),
            &mut from_memory_surface,
        )
        .unwrap();
    afresh
        .draw_frame(&curve_cut_by_a_scissor(), Scale(1.0), &mut afresh_surface)
        .unwrap();

    assert_eq!(from_memory.programs_in_memory().read, 1);
    assert_eq!(
        from_memory_surface.last_frame().unwrap(),
        afresh_surface.last_frame().unwrap()
    );
}

#[test]
fn programs_in_memory_beyond_their_bound_drop_the_oldest_first() {
    let mut renderer = keeping_in_memory(ProgramsInMemoryBound {
        programs: 1,
        bytes: usize::MAX,
    });
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();
    let whole = renderer.take_compiled_programs();

    renderer
        .draw_frame(&curve_cut_by_a_scissor(), Scale(1.0), &mut surface)
        .unwrap();

    assert_eq!(
        names_of(&whole),
        [
            "tessellate_MiddleOutShader + Disable Color",
            "QuadPerEdgeAAGeometryProcessor + Porter Duff",
            "DrawAtlasPathShader + Porter Duff"
        ]
    );
    assert_eq!(renderer.take_compiled_programs(), Vec::new());
    assert_eq!(
        renderer.programs_in_memory(),
        ProgramsInMemory {
            kept: 1,
            bytes: 4_136,
            read: 1
        }
    );
}

#[test]
fn programs_in_memory_beyond_their_bytes_drop_the_oldest_first() {
    let mut renderer = keeping_in_memory(ProgramsInMemoryBound {
        programs: usize::MAX,
        bytes: 1,
    });
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);

    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();

    assert_eq!(
        renderer.programs_in_memory(),
        ProgramsInMemory {
            kept: 0,
            bytes: 0,
            read: 0
        }
    );
}

#[test]
fn a_renderer_prepared_for_a_warm_up_alone_keeps_programs_in_memory_and_names_none() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .for_warm_up()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);

    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();

    assert!(!renderer.names_compiled_programs());
    assert_eq!(renderer.take_compiled_programs(), Vec::new());
    assert_eq!(
        renderer.programs_in_memory(),
        ProgramsInMemory {
            kept: 3,
            bytes: 15_356,
            read: 0
        }
    );
}

#[test]
fn a_renderer_started_on_the_software_driver_from_anothers_settings_names_and_keeps_programs_alike()
{
    let warmed_up = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .for_warm_up()
        .finish()
        .unwrap();
    let mut renderer = warmed_up
        .settings()
        .start(CardChoice::SoftwareDriver, None)
        .finish()
        .unwrap();
    drop(warmed_up);
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);

    renderer
        .draw_frame(&stroked_curve(), Scale(1.0), &mut surface)
        .unwrap();
    renderer
        .draw_frame(&curve_cut_by_a_scissor(), Scale(1.0), &mut surface)
        .unwrap();

    assert!(renderer.names_compiled_programs());
    assert_eq!(
        names_of(&renderer.take_compiled_programs()),
        [
            "tessellate_MiddleOutShader + Disable Color",
            "QuadPerEdgeAAGeometryProcessor + Porter Duff",
            "DrawAtlasPathShader + Porter Duff"
        ]
    );
    assert_eq!(
        renderer.programs_in_memory(),
        ProgramsInMemory {
            kept: 3,
            bytes: 15_356,
            read: 1
        }
    );
}

fn kept_apart_from_a_renderer_as_ganesh_never_stores_a_key_it_reads(
    programs: usize,
    bytes: usize,
) -> ProgramsKeptInMemory {
    ProgramsKeptInMemory::within(ProgramsInMemoryBound { programs, bytes })
}

#[test]
fn a_program_over_the_bytes_of_its_bound_is_not_kept_and_leaves_those_kept_before_it() {
    let mut kept = kept_apart_from_a_renderer_as_ganesh_never_stores_a_key_it_reads(8, 100);

    kept.keep(b"first", &[1; 20]);
    kept.keep(b"second", &[2; 30]);
    kept.keep(b"too large", &[3; 100]);

    assert_eq!(
        kept.programs_in_memory(),
        ProgramsInMemory {
            kept: 2,
            bytes: 61,
            read: 0
        }
    );
    assert_eq!(kept.read(b"first"), Some(vec![1; 20]));
    assert_eq!(kept.read(b"too large"), None);
}

#[test]
fn a_key_kept_again_in_memory_replaces_its_program_and_counts_its_bytes_once() {
    let mut kept = kept_apart_from_a_renderer_as_ganesh_never_stores_a_key_it_reads(2, 1_000);

    kept.keep(b"first", &[1; 20]);
    kept.keep(b"second", &[2; 30]);
    kept.keep(b"first", &[4; 10]);

    assert_eq!(
        kept.programs_in_memory(),
        ProgramsInMemory {
            kept: 2,
            bytes: 51,
            read: 0
        }
    );
    assert_eq!(kept.read(b"first"), Some(vec![4; 10]));
    assert_eq!(kept.read(b"second"), Some(vec![2; 30]));
}

fn toolbar_shadow() -> DisplayList {
    let mut shadow = DisplayList::new();
    shadow.push(DisplayItem::RoundedRectShadow(drawing::RoundedRectShadow {
        rect: rect(12.0, 40.0, 280.0, 44.0),
        corner_radius: 22.0,
        drop: 4.0,
        blur_deviation: 8.0,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 40,
        },
    }));
    shadow
}

#[test]
fn a_shadow_on_the_graphics_card_compiles_one_program_drawing_quads_and_no_blur() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);

    renderer
        .draw_frame(&toolbar_shadow(), Scale(3.0), &mut surface)
        .unwrap();

    assert_eq!(
        names_of(&renderer.take_compiled_programs()),
        ["QuadPerEdgeAAGeometryProcessor + Porter Duff"]
    );
}
