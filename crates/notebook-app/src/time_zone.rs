use host_contract::TimeZoneOffsets;
use notebook_model::{Time, TimeZone, TimeZoneChange};

const MILLISECONDS_IN_A_SECOND: i64 = 1000;

/// The zone the dates the app shows are read in, from the offsets the host gives in its preferences.
pub fn time_zone_from_offsets(offsets: &TimeZoneOffsets) -> TimeZone {
    let changes = offsets
        .changes
        .iter()
        .map(|change| TimeZoneChange {
            at: Time::from_unix_millis(change.at_unix_seconds * MILLISECONDS_IN_A_SECOND),
            offset_seconds: i64::from(change.offset_seconds),
        })
        .collect();
    TimeZone::new(i64::from(offsets.first_offset_seconds), changes)
}
