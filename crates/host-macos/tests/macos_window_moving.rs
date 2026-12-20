use geometry::Point;
use host_contract::HitKind;
use host_macos::WindowMovingPress;

const IN_THE_BAND: Point = Point::new(500.0, 31.0);

#[test]
fn a_press_on_bare_paper_in_the_top_32_points_is_held_to_move_the_window() {
    assert!(WindowMovingPress::held_at(IN_THE_BAND, HitKind::Background).is_some());
}

#[test]
fn a_press_on_bare_paper_under_the_top_32_points_goes_to_the_app() {
    for top in [32.0, 50.0, 65.0] {
        let press = WindowMovingPress::held_at(Point::new(500.0, top), HitKind::Background);
        assert_eq!(press, None, "a press {top} points down");
    }
}

#[test]
fn a_press_on_text_or_a_control_goes_to_the_app_however_far_up_it_is() {
    for under in [HitKind::Text, HitKind::Control, HitKind::Toolbar] {
        assert_eq!(WindowMovingPress::held_at(IN_THE_BAND, under), None);
    }
}

#[test]
fn a_held_press_moves_the_window_once_the_mouse_is_3_points_from_it() {
    let press = WindowMovingPress::held_at(IN_THE_BAND, HitKind::Background)
        .expect("a press on bare paper at the top is held");
    assert!(!press.moves_window_at(Point::new(502.0, 33.0)));
    assert!(press.moves_window_at(Point::new(503.0, 31.0)));
    assert!(press.moves_window_at(Point::new(500.0, 28.0)));
}
