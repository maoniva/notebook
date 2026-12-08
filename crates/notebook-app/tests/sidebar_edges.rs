use geometry::Size;
use host_contract::{HostRequest, PointerPhase, PointerShape};
use notebook_editor::OpenSidebars;

use crate::support::{mouse, open_small_library_with, pointer_shapes_asked_for};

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
        host.send_pointer(mouse(PointerPhase::Move, x, 300.0));
        host.refresh();
        shapes.extend(pointer_shapes_asked_for(&mut host));
    }

    assert_eq!(
        shapes,
        [HostRequest::PointerShape(PointerShape::ResizeSideways)]
    );
}
