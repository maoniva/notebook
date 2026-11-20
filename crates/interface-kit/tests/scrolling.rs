use geometry::{Point, Rect, Size};
use host_contract::{PointerKind, PointerPhase};
use interface_kit::{PointerLook, Row, RowItem, RowResponse};

use crate::support::{buttons_of, mouse, pointer, row_of};

fn narrow_row() -> Row {
    let mut row = row_of(&["1", "2", "3", "4", "5", "6"]);
    row.place_at(Point::new(100.0, 50.0));
    row.set_width(Some(100.0));
    row
}

const fn control(x: f32) -> Rect {
    Rect::new(Point::new(x, 55.0), Size::new(26.0, 26.0))
}

#[test]
fn a_row_given_a_width_narrower_than_its_controls_is_that_wide_and_starts_at_its_leading_end() {
    let row = narrow_row();
    assert_eq!(row.content_width(), 176.0);
    assert_eq!(
        row.rect(),
        Rect::new(Point::new(100.0, 50.0), Size::new(100.0, 36.0))
    );
    assert_eq!(row.control_rect(0), Some(control(105.0)));
    assert_eq!(row.control_rect(5), Some(control(245.0)));
}

#[test]
fn a_drag_along_the_row_scrolls_it_with_the_pointer_and_activates_nothing() {
    let mut row = narrow_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 150.0, 60.0));
    let short_move = row.handle_pointer(&mouse(PointerPhase::Move, 141.0, 60.0));
    assert!(short_move.taken);
    assert_eq!(row.control_rect(0), Some(control(105.0)));
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Held);
    let dragged = row.handle_pointer(&mouse(PointerPhase::Move, 110.0, 60.0));
    assert_eq!(
        dragged,
        RowResponse {
            taken: true,
            activated: None,
            redraw: true
        }
    );
    assert_eq!(row.control_rect(0), Some(control(65.0)));
    assert_eq!(row.control_look(1).unwrap().pointer, PointerLook::Away);
    let released = row.handle_pointer(&mouse(PointerPhase::Up, 110.0, 60.0));
    assert_eq!(released.activated, None);
    assert!(released.taken);
    assert_eq!(row.control_rect(0), Some(control(65.0)));
}

#[test]
fn a_drag_keeps_the_row_between_its_ends() {
    let mut row = narrow_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 190.0, 60.0));
    row.handle_pointer(&mouse(PointerPhase::Move, 0.0, 60.0));
    assert_eq!(row.control_rect(5), Some(control(169.0)));
    row.handle_pointer(&mouse(PointerPhase::Move, 400.0, 60.0));
    assert_eq!(row.control_rect(0), Some(control(105.0)));
}

#[test]
fn a_press_after_a_drag_reaches_the_control_now_under_it_and_does_not_scroll_the_row() {
    let mut row = narrow_row();
    let finger = |phase, x| pointer(PointerKind::Finger, phase, x, 60.0);
    row.handle_pointer(&finger(PointerPhase::Down, 190.0));
    row.handle_pointer(&finger(PointerPhase::Move, 114.0));
    row.handle_pointer(&finger(PointerPhase::Up, 114.0));
    assert_eq!(row.control_rect(5), Some(control(169.0)));
    row.handle_pointer(&finger(PointerPhase::Down, 180.0));
    row.handle_pointer(&finger(PointerPhase::Move, 184.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 184.0));
    assert_eq!(released.activated, Some(5));
    assert_eq!(row.control_rect(5), Some(control(169.0)));
}

#[test]
fn a_control_scrolled_out_of_the_row_is_not_hit() {
    let mut row = narrow_row();
    assert_eq!(row.control_at(Point::new(230.0, 60.0)), None);
    assert_eq!(row.control_at(Point::new(190.0, 60.0)), Some(3));
}

#[test]
fn new_items_keep_the_scroll_as_far_as_they_reach() {
    let mut row = narrow_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 190.0, 60.0));
    row.handle_pointer(&mouse(PointerPhase::Move, 0.0, 60.0));
    row.handle_pointer(&mouse(PointerPhase::Up, 0.0, 60.0));
    row.set_items(
        buttons_of(&["1", "2", "3", "4"])
            .into_iter()
            .map(RowItem::Control)
            .collect(),
    );
    assert_eq!(row.content_width(), 120.0);
    assert_eq!(row.control_rect(0), Some(control(85.0)));
}
