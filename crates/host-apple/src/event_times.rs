use std::time::Duration;

use objc2_quartz_core::CACurrentMediaTime;

/// How long ago the platform says an event happened.
///
/// `timestamp_s` is the event's `timestamp`, as `UITouch` and `NSEvent` give it: seconds since the system started, on
/// the clock `CACurrentMediaTime` reads. The answer is the
/// [`told_late_by`](host_contract::PointerEvent::told_late_by) of an event passed to the app now.
#[must_use]
pub fn time_since_event(timestamp_s: f64) -> Duration {
    Duration::try_from_secs_f64(CACurrentMediaTime() - timestamp_s).unwrap_or_default()
}
