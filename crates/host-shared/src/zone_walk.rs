use std::sync::Arc;

use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};

use crate::zone_file::OFFSETS_END_UNIX_SECONDS;

/// A zone the platform answers questions about one time at a time.
pub trait WalkedZone {
    /// The offset from UTC in effect at `at_unix_seconds`, in seconds, east of UTC above zero.
    fn offset_seconds_at(&self, at_unix_seconds: i64) -> i32;
    /// The first time after `at_unix_seconds` the zone's offset may change, if there is one.
    fn next_change_after(&self, at_unix_seconds: i64) -> Option<i64>;
}

/// The offsets from UTC `zone` gives from 1970 to 2100: its offset at the start of 1970, then each time it changes,
/// found by asking for the next change after the last one up to the start of 2100.
///
/// A change to the same offset is left out, and the walk ends at a change that is not after the one before it.
pub fn time_zone_offsets_from_walk(zone: &impl WalkedZone) -> TimeZoneOffsets {
    let first_offset_seconds = zone.offset_seconds_at(0);
    let mut changes: Vec<TimeZoneOffsetChange> = Vec::new();
    let mut walked_to = 0;
    while let Some(at_unix_seconds) = zone.next_change_after(walked_to) {
        if at_unix_seconds <= walked_to || at_unix_seconds >= OFFSETS_END_UNIX_SECONDS {
            break;
        }
        walked_to = at_unix_seconds;
        let offset_seconds = zone.offset_seconds_at(at_unix_seconds);
        let offset_before = changes
            .last()
            .map_or(first_offset_seconds, |last| last.offset_seconds);
        if offset_seconds != offset_before {
            changes.push(TimeZoneOffsetChange {
                at_unix_seconds,
                offset_seconds,
            });
        }
    }
    TimeZoneOffsets {
        first_offset_seconds,
        changes: Arc::from(changes),
    }
}
