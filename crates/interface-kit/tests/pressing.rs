use geometry::Point;
use host_contract::{PointerKind, PointerPhase};
use interface_kit::{ControlLook, PointerLook, Row, RowResponse};

use crate::support::{mouse, pointer, row_of};

fn placed_row() -> Row {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row
}

const PLAIN: ControlLook = ControlLook {
    enabled: true,
    on: false,
    pointer: PointerLook::Away,
    focused: false,
};

#[test]
fn a_press_and_a_release_on_a_control_activate_it_on_the_release() {
    let mut row = placed_row();
    let pressed = row.handle_pointer(&mouse(PointerPhase::Down, 140.0, 60.0));
    assert_eq!(
        pressed,
        RowResponse {
            taken: true,
            activated: None,
            redraw: true
        }
    );
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Held);
    let released = row.handle_pointer(&mouse(PointerPhase::Up, 141.0, 61.0));
    assert_eq!(
        released,
        RowResponse {
            taken: true,
            activated: Some(1),
            redraw: true
        }
    );
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Away);
}

#[test]
fn a_held_control_looks_held_only_while_the_pointer_is_over_it() {
    let mut row = placed_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 140.0, 60.0));
    let moved_off = row.handle_pointer(&mouse(PointerPhase::Move, 140.0, 120.0));
    assert!(moved_off.taken && moved_off.redraw);
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Away);
    row.handle_pointer(&mouse(PointerPhase::Move, 145.0, 70.0));
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Held);
}

#[test]
fn a_release_away_from_the_held_control_activates_nothing() {
    let mut row = placed_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 140.0, 60.0));
    row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 60.0));
    let released = row.handle_pointer(&mouse(PointerPhase::Up, 170.0, 60.0));
    assert_eq!(released.activated, None);
    assert!(released.taken);
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Away);
    assert_eq!(row.control_look(2).unwrap().pointer, PointerLook::Hovered);
}

#[test]
fn a_cancel_lets_go_of_the_held_control_and_activates_nothing() {
    let mut row = placed_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 140.0, 60.0));
    let cancelled = row.handle_pointer(&mouse(PointerPhase::Cancel, 140.0, 60.0));
    assert_eq!(
        cancelled,
        RowResponse {
            taken: true,
            activated: None,
            redraw: true
        }
    );
    let released = row.handle_pointer(&mouse(PointerPhase::Up, 140.0, 60.0));
    assert!(!released.taken);
    assert_eq!(released.activated, None);
}

#[test]
fn a_press_in_the_padding_is_taken_but_holds_no_control() {
    let mut row = placed_row();
    let pressed = row.handle_pointer(&mouse(PointerPhase::Down, 132.0, 60.0));
    assert!(pressed.taken);
    assert!((0..3).all(|index| row.control_look(index).unwrap().pointer == PointerLook::Away));
    assert_eq!(
        row.handle_pointer(&mouse(PointerPhase::Up, 132.0, 60.0))
            .activated,
        None
    );
}

#[test]
fn a_press_outside_the_row_is_not_taken() {
    let mut row = placed_row();
    let pressed = row.handle_pointer(&mouse(PointerPhase::Down, 40.0, 60.0));
    assert_eq!(
        pressed,
        RowResponse {
            taken: false,
            activated: None,
            redraw: false
        }
    );
}

#[test]
fn a_disabled_control_is_neither_held_nor_activated() {
    let mut row = placed_row();
    row.set_enabled(1, false);
    row.handle_pointer(&mouse(PointerPhase::Down, 140.0, 60.0));
    assert_eq!(
        row.control_look(1),
        Some(ControlLook {
            enabled: false,
            ..PLAIN
        })
    );
    assert_eq!(
        row.handle_pointer(&mouse(PointerPhase::Up, 140.0, 60.0))
            .activated,
        None
    );
}

#[test]
fn the_mouse_over_a_control_hovers_it_until_it_moves_away_or_leaves() {
    let mut row = placed_row();
    let moved = row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 60.0));
    assert_eq!(
        moved,
        RowResponse {
            taken: false,
            activated: None,
            redraw: true
        }
    );
    assert_eq!(
        row.control_look(2),
        Some(ControlLook {
            pointer: PointerLook::Hovered,
            ..PLAIN
        })
    );
    assert!(
        !row.handle_pointer(&mouse(PointerPhase::Move, 171.0, 61.0))
            .redraw
    );
    row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 160.0));
    assert_eq!(row.control_look(2), Some(PLAIN));
    row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 60.0));
    row.handle_pointer(&mouse(PointerPhase::Leave, 170.0, 60.0));
    assert_eq!(row.control_look(2), Some(PLAIN));
}

#[test]
fn a_finger_hovers_nothing_but_presses_as_the_mouse_does() {
    let mut row = placed_row();
    row.handle_pointer(&pointer(
        PointerKind::Finger,
        PointerPhase::Move,
        170.0,
        60.0,
    ));
    assert_eq!(row.control_look(2), Some(PLAIN));
    row.handle_pointer(&pointer(
        PointerKind::Finger,
        PointerPhase::Down,
        170.0,
        60.0,
    ));
    let released = row.handle_pointer(&pointer(PointerKind::Finger, PointerPhase::Up, 170.0, 60.0));
    assert_eq!(released.activated, Some(2));
}

#[test]
fn a_control_can_be_shown_on_and_focused() {
    let mut row = placed_row();
    row.set_on(0, true);
    row.set_focused(Some(2));
    assert_eq!(
        (row.control_look(0), row.control_look(2)),
        (
            Some(ControlLook { on: true, ..PLAIN }),
            Some(ControlLook {
                focused: true,
                ..PLAIN
            })
        )
    );
    row.set_focused(None);
    assert_eq!(row.control_look(2), Some(PLAIN));
}

#[test]
fn a_finger_takes_the_control_whose_column_of_the_row_it_presses_padding_and_gaps_included() {
    let mut row = placed_row();
    let finger = |phase, x, y| pointer(PointerKind::Finger, phase, x, y);
    row.handle_pointer(&finger(PointerPhase::Down, 101.0, 51.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 103.0, 84.0));
    assert_eq!(released.activated, Some(0));
    row.handle_pointer(&finger(PointerPhase::Down, 160.5, 85.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 191.0, 52.0));
    assert_eq!(released.activated, Some(2));
    row.handle_pointer(&finger(PointerPhase::Down, 159.5, 60.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 159.5, 60.0));
    assert_eq!(released.activated, Some(1));
}
