use std::time::Duration;

use geometry::Point;
use host_contract::{
    HostEvent, HostEventKind, HostTime, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};
use notebook_toolbar::HeldMouseButtons;

const fn mouse(phase: PointerPhase, button: Option<PointerButton>) -> HostEvent {
    HostEvent {
        time: HostTime(Duration::ZERO),
        kind: HostEventKind::Pointer(PointerEvent {
            pointer: PointerId(1),
            kind: PointerKind::Mouse,
            phase,
            position: Point::new(10.0, 10.0),
            button,
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        }),
    }
}

const fn right(phase: PointerPhase) -> HostEvent {
    mouse(phase, Some(PointerButton::Secondary))
}

const fn primary(phase: PointerPhase) -> HostEvent {
    mouse(phase, Some(PointerButton::Primary))
}

#[test]
fn a_right_button_pressed_over_the_open_bar_is_let_go_as_the_primary_one_after_the_bar_closed() {
    let mut buttons = HeldMouseButtons::default();

    let down = buttons.with_primary_button(right(PointerPhase::Down), true);
    let up = buttons.with_primary_button(right(PointerPhase::Up), false);

    assert_eq!(down, primary(PointerPhase::Down));
    assert_eq!(up, primary(PointerPhase::Up));
}

#[test]
fn a_cancelled_mouse_holds_no_button_to_let_go_as_the_primary_one() {
    let mut buttons = HeldMouseButtons::default();
    let _ = buttons.with_primary_button(right(PointerPhase::Down), true);

    let cancel = buttons.with_primary_button(mouse(PointerPhase::Cancel, None), true);
    let up = buttons.with_primary_button(right(PointerPhase::Up), false);

    assert_eq!(cancel, mouse(PointerPhase::Cancel, None));
    assert_eq!(up, right(PointerPhase::Up));
}

#[test]
fn a_right_button_whose_release_never_came_is_itself_when_pressed_again_with_the_bar_closed() {
    let mut buttons = HeldMouseButtons::default();
    let _ = buttons.with_primary_button(right(PointerPhase::Down), true);

    let down = buttons.with_primary_button(right(PointerPhase::Down), false);
    let up = buttons.with_primary_button(right(PointerPhase::Up), false);

    assert_eq!(down, right(PointerPhase::Down));
    assert_eq!(up, right(PointerPhase::Up));
}

#[test]
fn a_right_button_let_go_during_the_primary_button_s_press_leaves_that_press_going() {
    let mut buttons = HeldMouseButtons::default();
    let _ = buttons.with_primary_button(right(PointerPhase::Down), true);

    let down = buttons.with_primary_button(primary(PointerPhase::Down), false);
    let right_up = buttons.with_primary_button(right(PointerPhase::Up), false);
    let up = buttons.with_primary_button(primary(PointerPhase::Up), false);

    assert_eq!(down, primary(PointerPhase::Down));
    assert_eq!(right_up, right(PointerPhase::Up));
    assert_eq!(up, primary(PointerPhase::Up));
}

#[test]
fn a_right_button_pressed_over_the_open_bar_during_the_primary_button_s_press_is_itself() {
    let mut buttons = HeldMouseButtons::default();
    let _ = buttons.with_primary_button(primary(PointerPhase::Down), true);

    let down = buttons.with_primary_button(right(PointerPhase::Down), true);
    let up = buttons.with_primary_button(right(PointerPhase::Up), true);
    let _ = buttons.with_primary_button(primary(PointerPhase::Up), true);
    let down_after = buttons.with_primary_button(right(PointerPhase::Down), true);

    assert_eq!(down, right(PointerPhase::Down));
    assert_eq!(up, right(PointerPhase::Up));
    assert_eq!(down_after, primary(PointerPhase::Down));
}

#[test]
fn a_primary_press_whose_release_never_came_keeps_a_right_button_itself_until_the_primary_one_is_pressed_again()
 {
    let mut buttons = HeldMouseButtons::default();
    let _ = buttons.with_primary_button(primary(PointerPhase::Down), false);

    let right_down = buttons.with_primary_button(right(PointerPhase::Down), true);
    let _ = buttons.with_primary_button(right(PointerPhase::Up), true);
    let _ = buttons.with_primary_button(primary(PointerPhase::Down), true);
    let _ = buttons.with_primary_button(primary(PointerPhase::Up), true);
    let right_down_after = buttons.with_primary_button(right(PointerPhase::Down), true);

    assert_eq!(right_down, right(PointerPhase::Down));
    assert_eq!(right_down_after, primary(PointerPhase::Down));
}
