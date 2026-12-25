use std::sync::Arc;

use crate::Time;

pub const SECONDS_IN_A_DAY: i64 = 86_400;
pub const SECONDS_IN_AN_HOUR: i64 = 3_600;
pub const SECONDS_IN_A_MINUTE: i64 = 60;

/// Where a person is, as offsets from UTC and the times they change, read from no time zone database.
///
/// The changes are shared, so a clone allocates nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimeZone {
    first_offset_seconds: i64,
    changes: Option<Arc<[TimeZoneChange]>>,
}

/// A time a zone's offset from UTC changes, and the offset from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeZoneChange {
    /// The time the offset changes.
    pub at: Time,
    /// The offset from UTC from `at` on, in seconds, east of UTC above zero.
    pub offset_seconds: i64,
}

/// A time as it reads on a wall clock in a zone: its day, as days since the Unix epoch, and its hour and minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    /// The day, as days since the Unix epoch, as a written day is.
    pub day: i32,
    /// The hour, from 0 to 23.
    pub hour: u8,
    /// The minute, from 0 to 59.
    pub minute: u8,
}

impl TimeZone {
    /// UTC, whose offset is zero and never changes.
    pub const UTC: Self = Self {
        first_offset_seconds: 0,
        changes: None,
    };

    /// The zone whose offset is `first_offset_seconds` before its first change and each change's from its time on.
    /// The changes are put in order of their times.
    #[must_use]
    pub fn new(first_offset_seconds: i64, mut changes: Vec<TimeZoneChange>) -> Self {
        changes.sort_by_key(|change| change.at);
        Self {
            first_offset_seconds,
            changes: (!changes.is_empty()).then(|| changes.into()),
        }
    }

    /// The offset from UTC in effect at `time`, in seconds.
    #[must_use]
    pub fn offset_seconds_at(&self, time: Time) -> i64 {
        let changes = self.changes.as_deref().unwrap_or_default();
        let changes_by_then = changes.partition_point(|change| change.at <= time);
        changes_by_then
            .checked_sub(1)
            .and_then(|last| changes.get(last))
            .map_or(self.first_offset_seconds, |change| change.offset_seconds)
    }

    /// `time` as it reads on a wall clock in this zone.
    #[must_use]
    pub fn local_time(&self, time: Time) -> LocalTime {
        let seconds = time.unix_millis().div_euclid(1000) + self.offset_seconds_at(time);
        let second_of_day = seconds.rem_euclid(SECONDS_IN_A_DAY);
        LocalTime {
            day: day_within_i32(seconds.div_euclid(SECONDS_IN_A_DAY)),
            hour: u8::try_from(second_of_day / SECONDS_IN_AN_HOUR).unwrap_or(0),
            minute: u8::try_from(second_of_day % SECONDS_IN_AN_HOUR / SECONDS_IN_A_MINUTE)
                .unwrap_or(0),
        }
    }

    /// The day `time` falls on in this zone, as days since the Unix epoch.
    #[must_use]
    pub fn day_of(&self, time: Time) -> i32 {
        self.local_time(time).day
    }
}

fn day_within_i32(day: i64) -> i32 {
    i32::try_from(day).unwrap_or(if day < 0 { i32::MIN } else { i32::MAX })
}
