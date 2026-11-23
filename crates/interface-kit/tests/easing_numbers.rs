use std::time::Duration;

use host_contract::HostTime;
use interface_kit::{Ease, Eased, Easing};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

#[test]
fn an_eased_number_goes_to_its_goal_over_its_time_by_its_easing() {
    let eased = Eased::start(
        100.0,
        200.0,
        at(1000),
        Ease {
            millis: 180,
            easing: Easing::CubicOut,
        },
    );
    assert_eq!(eased.value(at(1000)), 100.0);
    assert_eq!(eased.value(at(1090)), 187.5);
    assert!(!eased.is_still(at(1179)));
    assert_eq!(eased.value(at(1180)), 200.0);
    assert!(eased.is_still(at(1180)));
}

#[test]
fn an_eased_number_sent_on_while_it_moves_goes_on_from_where_it_is() {
    let mut eased = Eased::start(
        0.0,
        100.0,
        at(0),
        Ease {
            millis: 100,
            easing: Easing::Linear,
        },
    );
    eased.head_for(0.0, at(40));
    assert_eq!(eased.value(at(40)), 40.0);
    assert_eq!(eased.value(at(90)), 20.0);
    assert_eq!(eased.value(at(140)), 0.0);
}

#[test]
fn an_eased_number_in_and_out_starts_and_ends_slowly() {
    let eased = Eased::start(
        0.0,
        1.0,
        at(0),
        Ease {
            millis: 400,
            easing: Easing::CubicInOut,
        },
    );
    assert_eq!(eased.value(at(100)), 0.0625);
    assert_eq!(eased.value(at(200)), 0.5);
    assert_eq!(eased.value(at(300)), 0.9375);
    assert_eq!(eased.value(at(400)), 1.0);
}

#[test]
fn a_still_eased_number_sent_on_goes_by_its_ease() {
    let mut eased = Eased::still_easing(
        0.3,
        Ease {
            millis: 400,
            easing: Easing::CubicInOut,
        },
    );
    assert!(eased.is_still(at(0)));
    eased.head_for(1.3, at(1000));
    assert!(!eased.is_still(at(1000)));
    assert_eq!(eased.value(at(1200)), 0.8);
    assert!(eased.is_still(at(1400)));
}
