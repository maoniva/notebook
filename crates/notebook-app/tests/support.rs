use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    Frame, HostRequest, HostState, Key, KeyEvent, KeyState, Modifiers, NamedKey, PointerButton,
    PointerEvent, PointerId, PointerKind, PointerPhase, ScrollDelta, ScrollEvent, ScrollPhase,
};
use host_test::{TestHost, linux_desktop_state};
use interface_kit::{ControlDescription, DescribesControls};
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;
use notebook_model::{BlockId, Time};
use notebook_test_support::{
    Recipe, ScratchFolder, make_generated_library, start_storage_that_answers_at_once,
};

pub const LAUNCH_TIME: Time = Time::from_unix_millis(1_790_000_000_000);
pub const WINDOW: Size = Size::new(480.0, 360.0);
pub const WIDE_WINDOW: Size = Size::new(1200.0, 700.0);
pub const WINDOW_SHOWING_THE_LAST_TWO_BLOCKS: Size = Size::new(480.0, 496.0);
pub const TESTS_WRITTEN_AT_TEXT_SIZE: u16 = 17;

/// A key event of the key for `character` in `state`, with `modifiers` held, writing the character only when no
/// modifier is held.
pub fn character_key(character: &str, modifiers: Modifiers, state: KeyState) -> KeyEvent {
    KeyEvent {
        key: Key::Character(character.to_owned()),
        state,
        repeat: false,
        modifiers,
        text: (modifiers == Modifiers::NONE).then(|| character.to_owned()),
    }
}

/// How the app describes the first control named `control`.
pub fn described_control(host: &TestHost<NotebookApp>, control: &str) -> ControlDescription {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id.control == control)
        .unwrap_or_else(|| panic!("the app describes no control `{control}`"))
        .clone()
}

/// Which sidebars are open.
pub const fn sidebars_open(notes: bool, info: bool) -> OpenSidebars {
    OpenSidebars { notes, info }
}

/// The middle of the first control named `control`.
pub fn middle_of_control(host: &TestHost<NotebookApp>, control: &str) -> Point {
    let rect = described_control(host, control).rect;
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

/// Presses and releases the key for `character` with `modifiers` held, and draws the frame after it.
pub fn type_key(host: &mut TestHost<NotebookApp>, character: &str, modifiers: Modifiers) {
    host.send_key(character_key(character, modifiers, KeyState::Pressed));
    host.send_key(character_key(character, modifiers, KeyState::Released));
    host.refresh();
}

/// Presses and releases `key` with `modifiers` held, and draws the frame after it.
pub fn tap_named_key_with(host: &mut TestHost<NotebookApp>, key: NamedKey, modifiers: Modifiers) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Named(key),
            state,
            repeat: false,
            modifiers,
            text: None,
        });
    }
    host.refresh();
}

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
    open_small_library_on_with(state, |app| app)
}

/// As [`open_small_library`], with the app changed by `change` before the host opens it.
pub fn open_small_library_with(
    size: Size,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> (TestHost<NotebookApp>, ScratchFolder) {
    open_small_library_on_with(linux_desktop_state(size), change)
}

/// As [`open_small_library_with`], on a host reporting `state`.
pub fn open_small_library_on_with(
    state: HostState,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> (TestHost<NotebookApp>, ScratchFolder) {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    (open_library_file_on(&path, state, change), test_folder)
}

/// The app on the test host, opening the library file at `path` in a window of `size`, changed by `change`.
pub fn open_library_file(
    path: &std::path::Path,
    size: Size,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> TestHost<NotebookApp> {
    open_library_file_on(path, linux_desktop_state(size), change)
}

fn open_library_file_on(
    path: &std::path::Path,
    state: HostState,
    change: impl FnOnce(NotebookApp) -> NotebookApp,
) -> TestHost<NotebookApp> {
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let app = NotebookApp::new(storage, path.to_path_buf(), LAUNCH_TIME, 0)
        .with_default_text_size(TESTS_WRITTEN_AT_TEXT_SIZE)
        .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default());
    TestHost::new(change(app), state)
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

/// Every item a frame draws outside groups, in drawing order, with the offset of the groups around it.
pub fn items_in_groups(frame: &Frame) -> Vec<(drawing::DisplayItem, Vector)> {
    fn gather(
        list: &drawing::DisplayList,
        offset: Vector,
        items: &mut Vec<(drawing::DisplayItem, Vector)>,
    ) {
        for item in list.items() {
            if let drawing::DisplayItem::Group(group) = item {
                gather(
                    &group.items,
                    Vector::new(offset.x + group.offset.x, offset.y + group.offset.y),
                    items,
                );
            } else {
                items.push((item.clone(), offset));
            }
        }
    }
    let mut items = Vec::new();
    gather(&frame.display_list, Vector::new(0.0, 0.0), &mut items);
    items
}

/// The tops of the glyph runs a frame draws, top to bottom, with repeats left out.
pub fn glyph_run_tops(frame: &Frame) -> Vec<f32> {
    let mut tops: Vec<f32> = items_in_groups(frame)
        .into_iter()
        .filter_map(|(item, offset)| match item {
            drawing::DisplayItem::GlyphRun(run) => Some(run.origin.y + offset.y),
            _ => None,
        })
        .collect();
    tops.dedup();
    tops
}

/// A mouse's event at a point, with the primary button for a press or a release.
pub const fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(x, y),
        button: if matches!(phase, PointerPhase::Down | PointerPhase::Up) {
            Some(PointerButton::Primary)
        } else {
            None
        },
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

/// The pointer shapes the app asked the host for since the requests were last taken, in order.
pub fn pointer_shapes_asked_for(host: &mut TestHost<NotebookApp>) -> Vec<HostRequest> {
    host.take_requests()
        .into_iter()
        .filter(|request| matches!(request, HostRequest::PointerShape(_)))
        .collect()
}
