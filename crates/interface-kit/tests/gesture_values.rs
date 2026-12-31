use std::time::Duration;

use host_contract::{GestureValues, PointerGestureValues, PointerKind};
use interface_kit::GestureValuesInEffect;

#[test]
fn a_platform_without_gesture_values_has_the_kits_own() {
    let of = |kind| GestureValuesInEffect::of(GestureValues::LEFT_TO_THE_KIT, kind);
    let of_a_mouse = GestureValuesInEffect {
        drag_distance: 4.0,
        hold_time: Duration::from_millis(500),
        hold_movement: 4.0,
        double_tap_distance: 4.0,
    };

    assert_eq!(
        of(PointerKind::Finger),
        GestureValuesInEffect {
            drag_distance: 10.0,
            hold_time: Duration::from_millis(500),
            hold_movement: 10.0,
            double_tap_distance: 45.0,
        }
    );
    assert_eq!(of(PointerKind::Mouse), of_a_mouse);
    assert_eq!(of(PointerKind::Pen), of_a_mouse);
}

#[test]
fn each_value_the_host_gives_takes_the_place_of_the_kits_own_for_that_pointer_alone() {
    let host = GestureValues {
        finger: PointerGestureValues {
            drag_distance: Some(16.0),
            hold_time: Some(Duration::from_millis(400)),
            ..PointerGestureValues::LEFT_TO_THE_KIT
        },
        mouse: PointerGestureValues {
            hold_movement: Some(2.0),
            double_tap_distance: Some(6.0),
            ..PointerGestureValues::LEFT_TO_THE_KIT
        },
    };

    assert_eq!(
        GestureValuesInEffect::of(host, PointerKind::Finger),
        GestureValuesInEffect {
            drag_distance: 16.0,
            hold_time: Duration::from_millis(400),
            hold_movement: 10.0,
            double_tap_distance: 45.0,
        }
    );
    assert_eq!(
        GestureValuesInEffect::of(host, PointerKind::Mouse),
        GestureValuesInEffect {
            drag_distance: 4.0,
            hold_time: Duration::from_millis(500),
            hold_movement: 2.0,
            double_tap_distance: 6.0,
        }
    );
}
