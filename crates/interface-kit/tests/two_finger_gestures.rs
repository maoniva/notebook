use geometry::Point;
use host_contract::{App, ContestOfFinger, PointerId, PointerPhase};
use interface_kit::{DragDirection, Gesture, GesturePhase, View, column};

use crate::bar_views::presses_drawn;
use crate::support::{finger, started_and_drawn};
use crate::view_tree::{Action, Values, presses, sized};

fn pinched_to_twice_its_size(values: &Values) -> View<Action> {
    column((
        column(())
            .named("photo")
            .style(sized(200.0, 100.0))
            .gesture(Gesture::pinch(|pinch| {
                match (pinch.phase, pinch.scale, pinch.centre) {
                    (GesturePhase::Moved, 2.0, Point { x: 120.0, y: 20.0 }) => Action::PressedInner,
                    (GesturePhase::Ended, ..) => Action::HideInner,
                    _ => Action::PressedOuter,
                }
            })),
        presses(values),
    ))
}

#[test]
fn a_pinch_says_how_far_apart_the_fingers_are_and_what_lies_between_them() {
    let mut app = started_and_drawn(pinched_to_twice_its_size);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(100.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(120.0, 20.0));
    finger(&mut app, 2, 30, PointerPhase::Move, Point::new(130.0, 20.0));
    finger(&mut app, 2, 40, PointerPhase::Move, Point::new(140.0, 20.0));
    finger(&mut app, 1, 50, PointerPhase::Up, Point::new(100.0, 20.0));
    finger(&mut app, 2, 60, PointerPhase::Move, Point::new(160.0, 20.0));
    finger(&mut app, 2, 70, PointerPhase::Up, Point::new(160.0, 20.0));

    assert_eq!(
        presses_drawn(&mut app, 80),
        [
            Action::PressedOuter,
            Action::PressedInner,
            Action::HideInner
        ]
    );
}

#[test]
fn a_pinch_holds_a_scroller_of_the_platform_up_until_its_finger_has_gone_the_drag_distance() {
    let mut app = started_and_drawn(pinched_to_twice_its_size);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(100.0, 20.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(100.0, 29.0));
    assert_eq!(
        app.contest_of_finger(PointerId(1)),
        ContestOfFinger::Undecided
    );
    finger(&mut app, 1, 30, PointerPhase::Move, Point::new(100.0, 30.0));
    assert_eq!(
        app.contest_of_finger(PointerId(1)),
        ContestOfFinger::LeftToThePlatform
    );
    finger(&mut app, 2, 40, PointerPhase::Down, Point::new(120.0, 30.0));
    finger(&mut app, 2, 50, PointerPhase::Move, Point::new(130.0, 30.0));

    assert_eq!(app.contest_of_finger(PointerId(1)), ContestOfFinger::Won);
    assert_eq!(app.contest_of_finger(PointerId(2)), ContestOfFinger::Won);
}

fn two_taps_and_a_pinch(values: &Values) -> View<Action> {
    column((
        column(())
            .named("photo")
            .style(sized(200.0, 100.0))
            .gesture(Gesture::pinch(|_| Action::PressedOuter))
            .gesture(Gesture::tap(Action::PressedInner)),
        presses(values),
    ))
}

#[test]
fn two_fingers_that_only_tap_a_view_that_is_pinched_tap_it_twice() {
    let mut app = started_and_drawn(two_taps_and_a_pinch);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(50.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(120.0, 20.0));
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(50.0, 20.0));
    finger(&mut app, 2, 40, PointerPhase::Up, Point::new(120.0, 20.0));

    assert_eq!(
        presses_drawn(&mut app, 50),
        [Action::PressedInner, Action::PressedInner]
    );
}

fn dragged_out_of_a_pinched_view(values: &Values) -> View<Action> {
    column((
        column((column(())
            .named("inner")
            .style(sized(200.0, 40.0))
            .gesture(Gesture::drag(&[DragDirection::Down], |_| {
                Action::PressedInner
            })),))
        .named("photo")
        .style(sized(200.0, 100.0))
        .gesture(Gesture::pinch(|_| Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn a_finger_that_another_gesture_won_is_no_finger_of_a_pinch() {
    let mut app = started_and_drawn(dragged_out_of_a_pinched_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(50.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(120.0, 80.0));
    finger(&mut app, 1, 30, PointerPhase::Move, Point::new(50.0, 30.0));
    finger(&mut app, 2, 40, PointerPhase::Move, Point::new(180.0, 80.0));

    assert_eq!(presses_drawn(&mut app, 50), [Action::PressedInner]);
}

fn pinch_that_says_when_it_moves_and_ends(values: &Values) -> View<Action> {
    column((
        column(())
            .named("photo")
            .style(sized(200.0, 100.0))
            .gesture(Gesture::pinch(|pinch| match pinch.phase {
                GesturePhase::Began => Action::PressedOuter,
                GesturePhase::Ended => Action::HideInner,
                GesturePhase::Moved | GesturePhase::Cancelled => Action::PressedInner,
            })),
        presses(values),
    ))
}

#[test]
fn a_second_pair_of_fingers_sends_nothing_into_a_pinch_under_way() {
    let mut app = started_and_drawn(pinch_that_says_when_it_moves_and_ends);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(60.0, 20.0));
    finger(&mut app, 2, 30, PointerPhase::Move, Point::new(70.0, 20.0));
    finger(&mut app, 3, 40, PointerPhase::Down, Point::new(100.0, 80.0));
    finger(&mut app, 4, 50, PointerPhase::Down, Point::new(140.0, 80.0));
    finger(&mut app, 4, 60, PointerPhase::Move, Point::new(150.0, 80.0));
    finger(&mut app, 3, 70, PointerPhase::Move, Point::new(90.0, 80.0));
    finger(&mut app, 3, 80, PointerPhase::Up, Point::new(90.0, 80.0));
    assert_eq!(presses_drawn(&mut app, 90), [Action::PressedOuter]);

    finger(&mut app, 1, 100, PointerPhase::Up, Point::new(20.0, 20.0));
    assert_eq!(
        presses_drawn(&mut app, 110),
        [Action::PressedOuter, Action::HideInner]
    );
}
