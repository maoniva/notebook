use drawing::{Colour, DisplayItem};
use geometry::Point;
use host_contract::{
    Frame, HostState, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
};
use host_test::{TestHost, linux_desktop_state};
use notebook_app::NotebookApp;
use notebook_test_support::ScratchFolder;

use crate::support::{
    LAUNCH_TIME, TESTS_WRITTEN_AT_TEXT_SIZE, WINDOW, items_in_groups, new_test_folder,
};

const LIGHT_SELECTION: Colour = Colour::opaque(199, 220, 250);

fn open_small_library_in(state: HostState) -> (TestHost<NotebookApp>, ScratchFolder) {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    notebook_test_support::make_generated_library(&notebook_test_support::Recipe::SMALL, &path)
        .expect("the small library is made");
    let storage = notebook_test_support::start_storage_that_answers_at_once()
        .expect("the storage thread starts");
    let app = NotebookApp::new(storage, path, LAUNCH_TIME, 0)
        .with_default_text_size(TESTS_WRITTEN_AT_TEXT_SIZE)
        .with_sidebars_at_first_launch(notebook_editor::OpenSidebars::default());
    (TestHost::new(app, state), test_folder)
}

fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(x, y),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

fn frame_after_a_drag(state: HostState) -> Frame {
    let (mut host, _library_folder) = open_small_library_in(state);
    host.refresh();
    host.send_pointer(mouse(PointerPhase::Down, 100.0, 100.0));
    host.send_pointer(mouse(PointerPhase::Move, 300.0, 300.0));
    host.send_pointer(mouse(PointerPhase::Up, 300.0, 300.0));
    assert!(
        host.app()
            .selection()
            .is_some_and(|selection| !selection.is_caret()),
        "the drag selects"
    );
    host.force_frame().clone()
}

fn fills_in(frame: &Frame, colour: Colour) -> usize {
    items_in_groups(frame)
        .iter()
        .filter(|(item, _)| matches!(item, DisplayItem::FillRect { colour: filled, .. } if *filled == colour))
        .count()
}

#[test]
fn the_app_draws_a_dragged_selection_when_the_host_does_not() {
    let frame = frame_after_a_drag(linux_desktop_state(WINDOW));

    assert_ne!(fills_in(&frame, LIGHT_SELECTION), 0);
}

#[test]
fn the_app_leaves_the_selection_out_of_the_display_list_when_the_host_draws_it() {
    let mut state = linux_desktop_state(WINDOW);
    state.abilities.draws_selection = true;

    let frame = frame_after_a_drag(state);

    assert_eq!(fills_in(&frame, LIGHT_SELECTION), 0);
}
