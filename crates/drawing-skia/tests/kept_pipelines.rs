use std::path::{Path, PathBuf};

use drawing::FrameRenderer;
use drawing_skia::{
    CardChoice, GraphicsCardRenderer, RendererPreparation, WARM_UP_FRAME_SIZE, warm_up_frame,
};
use geometry::Scale;

use crate::warm_up_frame::fonts;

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
    let mut surface = renderer.off_screen_surface(WARM_UP_FRAME_SIZE);
    renderer
        .draw_frame(&warm_up_frame(&fonts()), Scale(1.0), &mut surface)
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
