use geometry::Point;
use host_contract::PointerPhase;
use interface_kit::{DragDirection, Gesture, Length, Style, View, column};

use super::{Action, Values, pane_content, panes_with, started_with};

const FILLS: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

fn middle_pane_dragged_to_the_left(values: &Values) -> View<Action> {
    panes_with(values, |()| {
        pane_content(())
            .style(FILLS)
            .gesture(Gesture::drag(&[DragDirection::Left], |_| Action::Pressed))
    })
}

#[test]
fn a_view_on_a_pane_takes_the_drag_it_declares_and_leaves_the_other_way_to_the_panes() {
    let mut run = started_with(middle_pane_dragged_to_the_left);

    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 180.0, 10);
    assert!(!run.finger(PointerPhase::Move, 100.0, 20).pan_started());
    run.finger(PointerPhase::Up, 100.0, 30);
    assert_eq!(run.model.borrow().presses, 3);
    assert_eq!(run.middle_at(40), 0.0);

    run.finger(PointerPhase::Down, 200.0, 1000);
    assert!(run.finger(PointerPhase::Move, 220.0, 1010).pan_started());
    run.finger(PointerPhase::Move, 260.0, 1020);
    assert_eq!(run.model.borrow().presses, 3);
    assert_eq!(run.middle_at(1030), 40.0);
}

fn panes_in_a_view_dragged_sideways(values: &Values) -> View<Action> {
    column((panes_with(values, pane_content),))
        .style(FILLS)
        .gesture(Gesture::drag(
            &[DragDirection::Left, DragDirection::Right],
            |_| Action::Pressed,
        ))
}

#[test]
fn panes_of_the_older_routing_keep_their_pan_from_a_view_around_them() {
    let mut run = started_with(panes_in_a_view_dragged_sideways);

    run.finger(PointerPhase::Down, 200.0, 0);
    run.finger(PointerPhase::Move, 211.0, 10);
    assert!(run.finger(PointerPhase::Move, 260.0, 20).pan_started());

    assert_eq!(run.model.borrow().presses, 0);
}

#[test]
fn a_slanting_move_starts_no_pan_while_a_drag_declared_on_the_pane_may_still_win() {
    let mut run = started_with(middle_pane_dragged_to_the_left);

    run.finger_at(PointerPhase::Down, Point::new(200.0, 300.0), 0);
    let slanting = run.finger_at(PointerPhase::Move, Point::new(191.0, 308.0), 10);
    assert!(!slanting.pan_started());
    run.finger_at(PointerPhase::Move, Point::new(180.0, 308.0), 20);

    assert_eq!(run.model.borrow().presses, 1);
}
