use std::time::Duration;

use geometry::{Point, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_test::{TestHost, linux_desktop_state};
use host_test_apps::{ControlsApp, ControlsPage};
use reactive_values::derived_value_runs;

#[test]
fn a_press_and_its_frame_on_the_animation_page_leave_the_list_pages_rows_out() {
    let mut host = TestHost::new(
        ControlsApp::new(ControlsPage::Animation),
        linux_desktop_state(Size::new(400.0, 360.0)),
    );
    host.refresh();
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        host.send_pointer(PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position: Point::new(124.0, 34.0),
            button: Some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        });
    }

    assert!(host.refresh().is_some());
    assert_eq!(host.app().actions_applied().len(), 1);
    assert_eq!(derived_value_runs("list page rows"), Some(0));
}
