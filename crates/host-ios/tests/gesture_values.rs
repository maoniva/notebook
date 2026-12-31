use std::time::Duration;

use host_contract::{GestureValues, PointerGestureValues};
use host_ios::IOS_GESTURE_VALUES;

#[test]
fn a_finger_has_the_distances_and_times_of_ios_and_a_mouse_the_kits_own() {
    assert_eq!(
        IOS_GESTURE_VALUES,
        GestureValues {
            finger: PointerGestureValues {
                drag_distance: Some(10.0),
                hold_time: Some(Duration::from_millis(500)),
                hold_movement: Some(10.0),
                double_tap_distance: Some(45.0),
            },
            mouse: PointerGestureValues::LEFT_TO_THE_KIT,
        }
    );
}
