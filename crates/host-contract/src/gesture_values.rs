use std::time::Duration;

use crate::PointerKind;

/// The distances and times by which the platform tells gestures apart, for each kind of pointer.
///
/// The longest time between two taps of a double tap is
/// [`Preferences::double_click_interval`](crate::Preferences::double_click_interval).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureValues {
    /// For a finger.
    pub finger: PointerGestureValues,
    /// For a mouse, a trackpad's pointer and a pen.
    pub mouse: PointerGestureValues,
}

impl GestureValues {
    /// What a host reports whose platform has none of them.
    pub const LEFT_TO_THE_KIT: Self = Self {
        finger: PointerGestureValues::LEFT_TO_THE_KIT,
        mouse: PointerGestureValues::LEFT_TO_THE_KIT,
    };

    /// Those for a pointer of `kind`.
    #[must_use]
    pub const fn of(self, kind: PointerKind) -> PointerGestureValues {
        match kind {
            PointerKind::Finger => self.finger,
            PointerKind::Mouse | PointerKind::Pen => self.mouse,
        }
    }
}

/// The distances, in pixels, and times by which the platform tells the gestures of one kind of pointer apart, each
/// `None` where the platform has none, so that the interface kit's own counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerGestureValues {
    /// How far the pointer goes from where it went down before it drags.
    pub drag_distance: Option<f32>,
    /// How long the pointer rests before it holds.
    pub hold_time: Option<Duration>,
    /// How far the pointer may move from where it went down and still hold.
    pub hold_movement: Option<f32>,
    /// How far apart, in a straight line, two taps may be and still be a double tap.
    pub double_tap_distance: Option<f32>,
}

impl PointerGestureValues {
    /// What a host reports whose platform has none of them.
    pub const LEFT_TO_THE_KIT: Self = Self {
        drag_distance: None,
        hold_time: None,
        hold_movement: None,
        double_tap_distance: None,
    };
}
