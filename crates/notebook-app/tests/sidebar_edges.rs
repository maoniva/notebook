use geometry::{Point, Size};
use host_contract::{
    HostRequest, Modifiers, PointerEvent, PointerId, PointerKind, PointerPhase, PointerShape,
};
use host_test::TestHost;
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;

use crate::support::open_small_library_with;

const fn mouse_move(x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase: PointerPhase::Move,
        position: Point::new(x, y),
        button: None,
        modifiers: Modifiers::NONE,
    }
}

fn pointer_shapes_asked_for(host: &mut TestHost<NotebookApp>) -> Vec<HostRequest> {
    host.take_requests()
        .into_iter()
        .filter(|request| matches!(request, HostRequest::PointerShape(_)))
        .collect()
}

#[test]
fn moves_over_an_open_sidebar_s_edge_ask_for_the_resize_shape_once_and_shape_nothing_else() {
    let (mut host, _library_folder) = open_small_library_with(Size::new(1200.0, 700.0), |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: false,
        })
    });
    host.refresh();
    host.take_requests();

    let mut shapes = Vec::new();
    for x in [245.0, 247.0, 249.0, 251.0, 253.0] {
        host.send_pointer(mouse_move(x, 300.0));
        host.refresh();
        shapes.extend(pointer_shapes_asked_for(&mut host));
    }

    assert_eq!(
        shapes,
        [HostRequest::PointerShape(PointerShape::ResizeSideways)]
    );
}
