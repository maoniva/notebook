use std::time::Duration;

use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_shared::PressesUnderShownByPlatform;

const fn mouse(phase: PointerPhase, button: Option<PointerButton>, x: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(x, 40.0),
        button,
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    }
}

const fn press_at(x: f32) -> PointerEvent {
    mouse(PointerPhase::Down, Some(PointerButton::Primary), x)
}

const RELEASE: PointerEvent = mouse(PointerPhase::Up, Some(PointerButton::Primary), 30.0);

#[test]
fn a_press_that_is_down_is_cancelled_by_an_opening_menu_or_alert_and_its_release_goes_no_further() {
    let mut presses = PressesUnderShownByPlatform::default();
    assert!(!presses.follow_and_say_if_taken(&press_at(30.0)));

    assert_eq!(
        presses.take_cancels_of_presses_down(),
        [mouse(PointerPhase::Cancel, None, 30.0)]
    );
    assert!(presses.follow_and_say_if_taken(&RELEASE));
    assert!(!presses.follow_and_say_if_taken(&press_at(30.0)));
    assert!(!presses.follow_and_say_if_taken(&RELEASE));
    assert_eq!(presses.take_cancels_of_presses_down(), []);
}

#[test]
fn a_press_whose_release_never_came_is_replaced_by_the_pointer_s_next() {
    let mut presses = PressesUnderShownByPlatform::default();
    presses.follow_and_say_if_taken(&press_at(30.0));
    presses.follow_and_say_if_taken(&press_at(70.0));

    assert_eq!(
        presses.take_cancels_of_presses_down(),
        [mouse(PointerPhase::Cancel, None, 70.0)]
    );
}

#[test]
fn the_release_of_a_press_an_open_menu_or_alert_took_goes_no_further() {
    let mut presses = PressesUnderShownByPlatform::default();
    presses.take_press(PointerId(0));

    assert!(presses.follow_and_say_if_taken(&RELEASE));
    assert!(!presses.follow_and_say_if_taken(&RELEASE));
}
