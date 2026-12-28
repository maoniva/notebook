use std::time::Duration;

use host_contract::{Appearance, Preferences, TimeZoneOffsets};

/// The preferences a host reports while it reads none but the appearance from its platform.
///
/// They are the double click and caret blink intervals most platforms ship with, motion not reduced, body text at the
/// desktop's 13 points, the size of macOS's system font, UTC, and no misspelled word corrected and no sentence given
/// its capital as it is typed.
#[must_use]
pub fn fallback_preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
        body_text_size: 13,
        time_zone: TimeZoneOffsets::utc(),
        replaces_misspelled_words: false,
        capitalizes_sentences: false,
    }
}
