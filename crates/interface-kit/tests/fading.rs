use std::time::Duration;

use host_contract::HostTime;
use interface_kit::{Easing, Fade, FadeTimes};

const TIMES: FadeTimes = FadeTimes {
    in_millis: 100,
    out_millis: 200,
    out_easing: Easing::CubicOut,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

#[test]
fn a_fade_in_moves_evenly_and_a_fade_out_eases_out_as_a_cubic() {
    let mut fade = Fade::default();
    assert_eq!(fade.opacity(at(0), TIMES), 0);
    assert!(fade.show(true, at(0), TIMES));
    assert_eq!(fade.opacity(at(40), TIMES), 102);
    assert_eq!(fade.opacity(at(100), TIMES), 255);
    assert!(fade.is_still(at(100), TIMES));
    assert!(fade.show(false, at(100), TIMES));
    assert_eq!(fade.opacity(at(150), TIMES), 108);
    assert_eq!(fade.opacity(at(200), TIMES), 32);
    assert!(!fade.is_still(at(200), TIMES));
    assert_eq!(fade.opacity(at(300), TIMES), 0);
    assert!(fade.is_still(at(300), TIMES));
}

#[test]
fn a_fade_turned_back_goes_back_from_where_it_was_over_its_share_of_the_time() {
    let mut fade = Fade::default();
    fade.show(true, at(0), TIMES);
    assert!(fade.show(false, at(40), TIMES));
    assert_eq!(fade.opacity(at(40), TIMES), 102);
    assert_eq!(fade.opacity(at(80), TIMES), 13);
    assert_eq!(fade.opacity(at(120), TIMES), 0);
    fade.show(true, at(60), TIMES);
    assert_eq!(fade.opacity(at(60), TIMES), 43);
    assert_eq!(fade.opacity(at(120), TIMES), 196);
    assert_eq!(fade.opacity(at(144), TIMES), 255);
}

#[test]
fn a_fade_in_of_no_time_shows_whole_at_once_even_halfway_through_a_fade_out() {
    let times = FadeTimes {
        in_millis: 0,
        ..TIMES
    };
    let mut fade = Fade::default();
    fade.show(true, at(0), times);
    assert_eq!(fade.opacity(at(0), times), 255);
    fade.show(false, at(10), times);
    assert_eq!(fade.opacity(at(60), times), 108);
    assert!(fade.show(true, at(60), times));
    assert_eq!(fade.opacity(at(60), times), 255);
    assert!(fade.is_still(at(60), times));
}
