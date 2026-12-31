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
