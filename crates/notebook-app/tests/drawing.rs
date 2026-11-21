use geometry::Point;
use host_contract::{
    FrameRequest, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
};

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
    let app = host.app();
    let model = app.interface_model().clone();
    let loaded = app.loaded_blocks();
    let request = FrameRequest { time: host.time() };

    let first = app.draw(request);
    let second = app.draw(request);

    assert_eq!(first, shown);
    assert_eq!(second, shown);
    assert_eq!(app.interface_model(), &model);
    assert_eq!(app.loaded_blocks(), loaded);
}
