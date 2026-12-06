use geometry::Point;
use host_contract::{
    Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
};

use notebook_test_support::drawn_items;

use crate::support::{WINDOW, open_small_library};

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

#[test]
fn drawing_the_same_state_twice_gives_the_same_frame_and_changes_neither_model() {
    let (mut host, _library_folder) = open_small_library(WINDOW);
    host.set_window_focus(true);
    host.refresh();
    host.send_pointer(mouse(PointerPhase::Down, 100.0, 100.0));
    host.send_pointer(mouse(PointerPhase::Move, 300.0, 200.0));
    host.send_pointer(mouse(PointerPhase::Up, 300.0, 200.0));
    let shown = host.refresh().expect("the drag asks for a frame").clone();
    assert!(
        host.app().drawn_toolbar().is_some(),
        "the toolbar shows over the dragged selection"
    );
    let model = host.app().interface_model();
    let loaded = host.app().loaded_blocks();

    let first = host.force_frame().clone();
    let second = host.force_frame().clone();

    assert_eq!(drawn_items(&first), drawn_items(&shown));
    assert_eq!(drawn_items(&second), drawn_items(&shown));
    assert_eq!(host.app().interface_model(), model);
    assert_eq!(host.app().loaded_blocks(), loaded);
}
