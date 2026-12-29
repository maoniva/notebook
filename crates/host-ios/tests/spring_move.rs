use host_ios::{Refresh, SpringMove};

const REFRESH: Refresh = Refresh {
    came_at: 10.0,
    interval: 0.25,
};

const KEYBOARD_RISING: SpringMove = SpringMove {
    starts_away: 308.0,
    began: Some(100.0),
    seconds: 0.3833,
    stiffness_per_mass: 555.027,
    damping_per_mass: 47.118,
};

#[track_caller]
fn assert_within_a_tenth(is: f64, expected: f64) {
    assert!((is - expected).abs() < 0.1, "{is} is not {expected}");
}

#[test]
fn a_view_goes_the_way_core_animation_showed_the_keyboard_go_in_the_simulator() {
    let away = |milliseconds: f64| KEYBOARD_RISING.away_at(100.0 + milliseconds / 1000.0);

    assert_within_a_tenth(away(0.0), 308.0);
    assert_within_a_tenth(away(36.01), 243.71);
    assert_within_a_tenth(away(119.0), 70.99);
    assert_within_a_tenth(away(202.34), 15.11);
    assert_within_a_tenth(away(302.35), 2.02);
}

#[test]
fn a_view_is_where_its_move_starts_until_it_begins_and_where_it_is_laid_out_once_it_ends() {
    assert_eq!(KEYBOARD_RISING.away_at(99.0), 308.0);
    assert_eq!(KEYBOARD_RISING.away_at(100.4), 0.0);
}

#[test]
fn a_view_whose_move_core_animation_has_yet_to_begin_is_where_the_move_starts() {
    let not_begun = SpringMove {
        began: None,
        ..KEYBOARD_RISING
    };

    assert_eq!(not_begun.away_at(1000.0), 308.0);
}

#[test]
fn a_spring_damped_past_the_critical_moves_as_the_critical_one_does() {
    let overdamped = SpringMove {
        damping_per_mass: 166.7,
        ..KEYBOARD_RISING
    };

    assert_within_a_tenth(overdamped.away_at(100.119), 70.99);
}

#[test]
fn a_spring_damped_less_goes_past_where_the_view_is_laid_out() {
    let bouncy = SpringMove {
        starts_away: 100.0,
        began: Some(0.0),
        seconds: 2.0,
        stiffness_per_mass: 101.0,
        damping_per_mass: 2.0,
    };

    assert_within_a_tenth(bouncy.away_at(std::f64::consts::PI / 10.0), -73.04);
}

#[test]
fn a_frame_drawn_on_time_is_shown_as_long_after_its_refresh_as_the_display_takes() {
    assert_eq!(REFRESH.frame_shown_at(10.05, 0.25), 10.25);
    assert_eq!(REFRESH.frame_shown_at(10.05, 0.125), 10.125);
}

#[test]
fn a_frame_drawn_after_more_refreshes_went_by_counts_from_the_last_of_them() {
    assert_eq!(REFRESH.frame_shown_at(10.55, 0.25), 10.75);
    assert_eq!(REFRESH.frame_shown_at(10.55, 0.125), 10.625);
}

#[test]
fn a_spring_slowed_ten_times_is_where_it_was_ten_times_sooner() {
    let slowed = KEYBOARD_RISING.at_speed(0.1);

    assert_within_a_tenth(slowed.away_at(101.19), 70.99);
    assert_within_a_tenth(slowed.away_at(103.0235), 2.02);
    assert_eq!(slowed.away_at(103.9), 0.0);
}
