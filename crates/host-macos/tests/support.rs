use std::time::Duration;

use geometry::Insets;
use host_apple::ViewSize;
use host_contract::{Appearance, HostTime, Preferences};

pub const AT_START: HostTime = HostTime(Duration::ZERO);

pub const WINDOW: ViewSize = ViewSize {
    width: 1200.0,
    height: 900.0,
    scale: 2.0,
    window_buttons: None,
    covered: Insets {
        top: 28.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    },
};

pub fn preferences() -> Preferences {
    Preferences {
        appearance: Appearance::Light,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
        body_text_size: 13,
        time_zone: host_contract::TimeZoneOffsets::utc(),
        replaces_misspelled_words: false,
        capitalizes_sentences: false,
    }
}
