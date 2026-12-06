use geometry::{Point, Size, Vector};
use host_contract::{Frame, HostState, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase};
use host_test::{TestHost, linux_desktop_state};
use notebook_app::NotebookApp;
use notebook_model::{BlockId, Time};
use notebook_test_support::{
    Recipe, ScratchFolder, make_generated_library, start_storage_that_answers_at_once,
};

pub const LAUNCH_TIME: Time = Time::from_unix_millis(1_790_000_000_000);
pub const WINDOW: Size = Size::new(480.0, 360.0);
pub const TESTS_WRITTEN_AT_TEXT_SIZE: u16 = 17;

/// A new, empty folder for one test's files, removed when the test passes.
pub fn new_test_folder() -> ScratchFolder {
    ScratchFolder::new("tests/notebook-app").expect("the test folder is made")
}

/// The app on the test host, opening a new copy of the small generated library in a window of `size`, and the
/// library's folder, which goes when the test passes.
pub fn open_small_library(size: Size) -> (TestHost<NotebookApp>, ScratchFolder) {
    open_small_library_with(size, |app| app)
}

/// As [`open_small_library`], on a host reporting `state`.
pub fn open_small_library_on(state: HostState) -> (TestHost<NotebookApp>, ScratchFolder) {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let app = NotebookApp::new(storage, path, LAUNCH_TIME, 0)
        .with_default_text_size(TESTS_WRITTEN_AT_TEXT_SIZE)
        .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default());
    (TestHost::new(app, state), test_folder)
}

/// As [`open_small_library`], with the app changed by `change` before the host opens it.
pub fn open_small_library_with(
    size: Size,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> (TestHost<NotebookApp>, ScratchFolder) {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    (open_library_file(&path, size, change), test_folder)
}

/// The app on the test host, opening the library file at `path` in a window of `size`, changed by `change`.
pub fn open_library_file(
    path: &std::path::Path,
    size: Size,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> TestHost<NotebookApp> {
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let app = NotebookApp::new(storage, path.to_path_buf(), LAUNCH_TIME, 0)
        .with_default_text_size(TESTS_WRITTEN_AT_TEXT_SIZE)
        .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default());
    TestHost::new(change(app), linux_desktop_state(size))
}

/// The place of a block of the small library in notebook order, counted from 0.
pub fn place_in_small_library(block: BlockId) -> usize {
    Recipe::SMALL
        .content()
        .blocks
        .iter()
        .position(|note_block| note_block.block.id() == block)
        .expect("the block is in the small library")
}

pub fn places(blocks: impl IntoIterator<Item = BlockId>) -> Vec<usize> {
    blocks.into_iter().map(place_in_small_library).collect()
}

pub const fn wheel(lines: f32) -> ScrollEvent {
    ScrollEvent {
        delta: ScrollDelta::Lines(Vector::new(0.0, lines)),
        phase: ScrollPhase::Wheel,
        position: Point::new(240.0, 180.0),
        modifiers: Modifiers::NONE,
    }
}

/// The tops of the glyph runs a frame draws, top to bottom, with repeats left out.
pub fn glyph_run_tops(frame: &Frame) -> Vec<f32> {
    let mut tops: Vec<f32> = frame
        .display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            drawing::DisplayItem::GlyphRun(run) => Some(run.origin.y),
            drawing::DisplayItem::FillRect { .. }
            | drawing::DisplayItem::FillRoundedRect { .. }
            | drawing::DisplayItem::RoundedRectShadow(_)
            | drawing::DisplayItem::StrokePath { .. }
            | drawing::DisplayItem::Clip { .. }
            | drawing::DisplayItem::FillRectFadingDown { .. }
            | drawing::DisplayItem::FillRectFadingUp { .. }
            | drawing::DisplayItem::Faded { .. }
            | drawing::DisplayItem::Scaled { .. } => None,
        })
        .collect();
    tops.dedup();
    tops
}
