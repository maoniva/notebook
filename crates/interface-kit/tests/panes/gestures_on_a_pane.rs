use host_contract::PointerPhase;
use interface_kit::{DragDirection, Gesture, Length, Style, View};

use super::{Action, Values, pane_content, panes_with, started_with};

fn middle_pane_dragged_to_the_left(values: &Values) -> View<Action> {
    panes_with(values, |()| {
        pane_content(())
            .style(Style {
                width: Length::Fill,
                height: Length::Fill,
                ..Style::COLUMN
            })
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
