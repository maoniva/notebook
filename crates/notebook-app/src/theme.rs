use interface_kit::{Ease, Easing};

pub const CHROME_FADE: Ease = Ease {
    millis: 400,
    easing: Easing::CubicInOut,
};

pub const RESTING_OPACITY: f64 = 0.3;

pub const FOOT_FOLLOWS_KEYBOARD: Ease = Ease {
    millis: 250,
    easing: Easing::CubicOut,
};

pub const SEARCH_FIELD_GROWS: Ease = Ease {
    millis: 250,
    easing: Easing::CubicOut,
};

pub const BOTTOM_FADE_BEYOND_COVERED: f32 = 10.0;
