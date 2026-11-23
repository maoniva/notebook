use std::time::Duration;

use host_contract::{Appearance, Preferences};

/// The preferences a host reports while it reads none but the appearance from its platform.
///
/// They are the double click and caret blink intervals most platforms ship with, motion not reduced, and body text at
/// the desktop's 13 points, the size of macOS's system font.
#[must_use]
pub const fn fallback_preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
        body_text_size: 13,
    }
}
