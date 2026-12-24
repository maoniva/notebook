use crate::{BarMotion, Easing, FadeTimes, GrowTimes, Spring};

pub(super) const MOUSE_BAR_MOTION: BarMotion = BarMotion::Fade(FadeTimes {
    in_millis: 0,
    out_millis: 240,
    out_easing: Easing::CubicOut,
});

pub(super) const FINGER_BAR_MOTION: BarMotion = BarMotion::Grow(GrowTimes {
    grow: Spring {
        response_millis: 192,
        damping_percent: 85,
        settle_millis: 266,
    },
    shrink: Spring {
        response_millis: 228,
        damping_percent: 85,
        settle_millis: 315,
    },
    smallest_percent: 20,
});
