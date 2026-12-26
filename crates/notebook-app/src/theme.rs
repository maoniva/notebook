use interface_kit::{Ease, Easing};

pub const CHROME_FADE: Ease = Ease {
    millis: 400,
    easing: Easing::CubicInOut,
};

pub const RESTING_OPACITY: f64 = 0.3;

pub const STRIP_FADE_BELOW_COVERED_TOP: f32 = 60.0;

pub const STRIP_FADE_ABOVE_COVERED_BOTTOM: f32 = 10.0;

pub const FOOT_FOLLOWS_KEYBOARD: Ease = Ease {
    millis: 250,
    easing: Easing::CubicOut,
};

pub const TEXT_FOLLOWS_KEYBOARD: Ease = FOOT_FOLLOWS_KEYBOARD;

pub const BOTTOM_FADE_BEYOND_COVERED: f32 = 10.0;
