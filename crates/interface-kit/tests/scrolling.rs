use geometry::{Point, Rect, Size};
use host_contract::{PointerKind, PointerPhase};
use interface_kit::{PointerLook, Row, RowResponse};

use crate::support::{mouse, pointer, row_of};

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
fn a_row_scrolled_by_an_offset_draws_and_hits_its_controls_that_far_along() {
    let mut row = narrow_row();

    row.set_scroll_offset(40.0);

    assert_eq!(row.scroll_offset(), 40.0);
    assert_eq!(row.control_rect(0), Some(control(65.0)));
    assert_eq!(row.control_at(Point::new(190.0, 60.0)), Some(4));
}

#[test]
fn a_row_scrolled_past_an_end_while_a_scroller_bounces_is_drawn_there() {
    let mut row = narrow_row();

    row.set_scroll_offset(-12.0);

    assert_eq!(row.control_rect(0), Some(control(117.0)));
}

#[test]
fn a_press_that_moves_along_the_row_holds_its_control_and_scrolls_nothing() {
    let mut row = narrow_row();
    row.handle_pointer(&mouse(PointerPhase::Down, 150.0, 60.0));

    let dragged = row.handle_pointer(&mouse(PointerPhase::Move, 110.0, 60.0));
    let released = row.handle_pointer(&mouse(PointerPhase::Up, 110.0, 60.0));

    assert!(dragged.taken);
    assert_eq!(row.control_rect(0), Some(control(105.0)));
    assert_eq!(released.activated, None);
}

#[test]
fn a_press_the_platform_takes_for_a_scroll_lets_go_and_activates_nothing() {
    let mut row = narrow_row();
    let finger = |phase, x| pointer(PointerKind::Finger, phase, x, 60.0);
    row.handle_pointer(&finger(PointerPhase::Down, 150.0));
    let held = row.control_look(1).unwrap().pointer;

    let cancelled = row.handle_pointer(&finger(PointerPhase::Cancel, 150.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 150.0));

    assert_eq!(held, PointerLook::Held);
    assert_eq!(
        cancelled,
        RowResponse {
            taken: true,
            activated: None,
            redraw: true
        }
    );
    assert_eq!(released.activated, None);
}

#[test]
fn a_press_on_a_scrolled_row_reaches_the_control_now_under_it() {
    let mut row = narrow_row();
    let finger = |phase, x| pointer(PointerKind::Finger, phase, x, 60.0);
    row.set_scroll_offset(76.0);

    row.handle_pointer(&finger(PointerPhase::Down, 180.0));
    row.handle_pointer(&finger(PointerPhase::Move, 184.0));
    let released = row.handle_pointer(&finger(PointerPhase::Up, 184.0));

    assert_eq!(released.activated, Some(5));
    assert_eq!(row.control_rect(5), Some(control(169.0)));
}

#[test]
fn a_control_scrolled_out_of_the_row_is_not_hit() {
    let row = narrow_row();
    assert_eq!(row.control_at(Point::new(230.0, 60.0)), None);
    assert_eq!(row.control_at(Point::new(190.0, 60.0)), Some(3));
}
