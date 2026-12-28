use objc2::AllocAnyThread;
use objc2_foundation::{NSNumber, NSUserDefaults, ns_string};

/// Whether iOS's Auto-Capitalization switch is on, as the keyboard's own defaults hold it.
///
/// They hold nothing while the switch is on or never touched, nor where iOS lets the app read nothing.
pub fn keyboard_capitalizes_sentences() -> bool {
    NSUserDefaults::initWithSuiteName(
        NSUserDefaults::alloc(),
        Some(ns_string!("com.apple.keyboard.preferences")),
    )
    .and_then(|defaults| defaults.objectForKey(ns_string!("KeyboardAutocapitalization")))
    .and_then(|value| value.downcast::<NSNumber>().ok())
    .is_none_or(|switch| switch.boolValue())
}
