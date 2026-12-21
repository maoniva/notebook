use std::cell::Cell;
use std::ptr::NonNull;
use std::time::Duration;

use block2::RcBlock;
use host_contract::TimeZoneOffsets;
use host_shared::zone_walk::{WalkedZone, time_zone_offsets_from_walk};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{
    NSDate, NSNotification, NSNotificationCenter, NSOperationQueue,
    NSSystemTimeZoneDidChangeNotification, NSTimeZone,
};

struct FoundationZone(Retained<NSTimeZone>);

impl WalkedZone for FoundationZone {
    fn offset_seconds_at(&self, at_unix_seconds: i64) -> i32 {
        let seconds_from_utc = self.0.secondsFromGMTForDate(&date_at(at_unix_seconds));
        i32::try_from(seconds_from_utc).unwrap_or(0)
    }

    fn next_change_after(&self, at_unix_seconds: i64) -> Option<i64> {
        let next = self
            .0
            .nextDaylightSavingTimeTransitionAfterDate(&date_at(at_unix_seconds))?;
        let since_1970 = Duration::try_from_secs_f64(next.timeIntervalSince1970()).ok()?;
        i64::try_from(since_1970.as_secs()).ok()
    }
}

fn date_at(at_unix_seconds: i64) -> Retained<NSDate> {
    let since_1970 = Duration::from_secs(u64::try_from(at_unix_seconds).unwrap_or(0));
    NSDate::dateWithTimeIntervalSince1970(since_1970.as_secs_f64())
}

/// The offsets from UTC of the zone the system is set to now, from 1970 to 2100, read afresh: the system's zone is
/// reset first, so a call after the system's zone changes reads the new one.
///
/// It asks Foundation for each change in turn, a few hundred calls, so a host calls it at start and on the system's
/// notice of a new zone, and keeps what it gives.
#[must_use]
pub fn system_time_zone_offsets() -> TimeZoneOffsets {
    NSTimeZone::resetSystemTimeZone();
    time_zone_offsets_from_walk(&FoundationZone(NSTimeZone::localTimeZone()))
}

/// Calls `follow` on the main thread each time the system's time zone changes, until the process ends.
///
/// `follow` should hold what it reaches weakly, since the notification centre keeps it to the end. A notice that
/// arrives while `follow` runs is passed over, since [`system_time_zone_offsets`] resets the system's zone, which may
/// post one itself.
pub fn watch_system_time_zone(_main_thread: MainThreadMarker, follow: impl Fn() + 'static) {
    let is_following = Cell::new(false);
    let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
        if !is_following.replace(true) {
            follow();
            is_following.set(false);
        }
    });
    // SAFETY: the block is called only on the main queue, whatever thread posts the notification, and the marker shows
    // that `follow` was made on the main thread too. The name is a constant string Foundation defines and never
    // frees. The centre keeps the returned observer, and with it the block, until the process ends, so neither is
    // freed on another thread.
    let _observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSSystemTimeZoneDidChangeNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &block,
        )
    };
}
