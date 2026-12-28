use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSNumber, NSUserDefaults, ns_string};

/// What this app reads of iOS's own Auto-Capitalization switch, as a line for the app's own defaults and one for the
/// keyboard's: `on`, `off`, or `not readable`.
pub fn capitals_switch_as_read() -> String {
    let of_the_app = NSUserDefaults::standardUserDefaults();
    let of_the_keyboard = NSUserDefaults::initWithSuiteName(
        NSUserDefaults::alloc(),
        Some(ns_string!("com.apple.keyboard.preferences")),
    );
    format!(
        "app's defaults: {}\nkeyboard's defaults: {}\n",
        switch_in(Some(of_the_app)),
        switch_in(of_the_keyboard)
    )
}

fn switch_in(defaults: Option<Retained<NSUserDefaults>>) -> &'static str {
    let value: Option<Retained<AnyObject>> = defaults
        .and_then(|defaults| defaults.objectForKey(ns_string!("KeyboardAutocapitalization")));
    match value.and_then(|value| value.downcast::<NSNumber>().ok()) {
        Some(number) if number.boolValue() => "on",
        Some(_) => "off",
        None => "not readable",
    }
}
