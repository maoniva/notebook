use geometry::Point;
use host_macos::{DragGoes, PressGoes, PressPlace, ReleaseGoes, WindowMoving};

const BARE_PAPER_AT_THE_TOP: PressPlace = PressPlace {
    position: Point::new(500.0, 31.0),
    on_bare_paper: true,
    in_full_screen: false,
    activates_window: false,
};
const FURTHER_AWAY: Point = Point::new(503.0, 31.0);

fn pressed(place: PressPlace) -> WindowMoving<&'static str> {
    let mut moving = WindowMoving::default();
    let _ = moving.press("the press", place);
    moving
}

#[test]
fn a_press_on_bare_paper_in_the_top_32_points_is_held_from_the_app() {
    let mut moving = WindowMoving::default();
    assert_eq!(
        moving.press("the press", BARE_PAPER_AT_THE_TOP),
        PressGoes::Nowhere
    );
}

#[test]
fn a_press_on_bare_paper_under_the_top_32_points_goes_to_the_app_with_its_drag_and_release() {
    for top in [32.0, 50.0, 65.0] {
        let mut moving = WindowMoving::default();
        let place = PressPlace {
            position: Point::new(500.0, top),
            ..BARE_PAPER_AT_THE_TOP
        };
        assert_eq!(moving.press("the press", place), PressGoes::ToApp);
        assert_eq!(moving.drag(FURTHER_AWAY), DragGoes::ToApp);
        assert_eq!(moving.release(), ReleaseGoes::ToApp);
    }
}

#[test]
fn a_press_on_more_than_paper_or_in_full_screen_goes_to_the_app() {
    let on_text = PressPlace {
        on_bare_paper: false,
        ..BARE_PAPER_AT_THE_TOP
    };
    let in_full_screen = PressPlace {
        in_full_screen: true,
        ..BARE_PAPER_AT_THE_TOP
    };
    for place in [on_text, in_full_screen] {
        let mut moving = WindowMoving::default();
        assert_eq!(moving.press("the press", place), PressGoes::ToApp);
        assert_eq!(moving.drag(FURTHER_AWAY), DragGoes::ToApp);
    }
}

#[test]
fn a_held_press_moves_the_window_by_itself_once_the_mouse_is_3_points_from_it() {
    let mut moving = pressed(BARE_PAPER_AT_THE_TOP);
    assert_eq!(moving.drag(Point::new(502.0, 33.0)), DragGoes::Nowhere);
    assert_eq!(
        moving.drag(Point::new(500.0, 28.0)),
        DragGoes::MovesWindow("the press")
    );
}

#[test]
fn the_rest_of_a_drag_that_moved_the_window_and_its_release_go_nowhere() {
    let mut moving = pressed(BARE_PAPER_AT_THE_TOP);
    let _ = moving.drag(FURTHER_AWAY);
    assert_eq!(moving.drag(Point::new(600.0, 90.0)), DragGoes::Nowhere);
    assert_eq!(moving.release(), ReleaseGoes::Nowhere);
    assert_eq!(moving.drag(FURTHER_AWAY), DragGoes::ToApp);
}

#[test]
fn a_held_press_that_moved_no_window_goes_to_the_app_before_its_release() {
    let mut moving = pressed(BARE_PAPER_AT_THE_TOP);
    assert_eq!(moving.release(), ReleaseGoes::ToAppAfter("the press"));
    assert_eq!(moving.release(), ReleaseGoes::ToApp);
}

#[test]
fn a_first_press_on_an_inactive_window_moves_it_or_else_only_activates_it() {
    let first_press = PressPlace {
        activates_window: true,
        ..BARE_PAPER_AT_THE_TOP
    };
    assert_eq!(
        pressed(first_press).drag(FURTHER_AWAY),
        DragGoes::MovesWindow("the press")
    );
    assert_eq!(pressed(first_press).release(), ReleaseGoes::Nowhere);
}

#[test]
fn an_inactive_window_takes_its_first_press_only_where_a_drag_would_move_it() {
    let on_bare_paper = PressPlace {
        activates_window: true,
        ..BARE_PAPER_AT_THE_TOP
    };
    let on_text = PressPlace {
        on_bare_paper: false,
        ..on_bare_paper
    };
    assert!(on_bare_paper.may_move_window());
    assert!(!on_text.may_move_window());
}

#[test]
fn a_held_press_goes_to_the_app_before_a_press_of_the_other_button_and_the_rest_follows_as_it_comes()
 {
    let mut moving = pressed(BARE_PAPER_AT_THE_TOP);
    assert_eq!(moving.other_button_pressed(), Some("the press"));
    assert_eq!(moving.other_button_pressed(), None);
    assert_eq!(moving.drag(FURTHER_AWAY), DragGoes::ToApp);
    assert_eq!(moving.release(), ReleaseGoes::ToApp);
}

#[test]
fn a_press_of_the_other_button_sends_on_no_press_that_activated_or_moved_the_window() {
    let mut activating = pressed(PressPlace {
        activates_window: true,
        ..BARE_PAPER_AT_THE_TOP
    });
    assert_eq!(activating.other_button_pressed(), None);
    assert_eq!(activating.release(), ReleaseGoes::Nowhere);

    let mut moved = pressed(BARE_PAPER_AT_THE_TOP);
    let _ = moved.drag(FURTHER_AWAY);
    assert_eq!(moved.other_button_pressed(), None);
    assert_eq!(moved.release(), ReleaseGoes::Nowhere);
}
