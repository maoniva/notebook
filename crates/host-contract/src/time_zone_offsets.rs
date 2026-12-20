use std::sync::Arc;

/// Where the person is, as the platform's zone data gives it from 1970 to 2100: the offset from UTC at the start of
/// 1970 and each time it changes after.
///
/// The changes are shared, so a clone does not copy them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimeZoneOffsets {
    /// The offset from UTC at the start of 1970, in seconds, east of UTC above zero.
    pub first_offset_seconds: i32,
    /// Each time the offset changes, in order of time, from 1970 up to the start of 2100.
    pub changes: Arc<[TimeZoneOffsetChange]>,
}

/// A time a zone's offset from UTC changes, and the offset from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimeZoneOffsetChange {
    /// The time the offset changes, in seconds since the Unix epoch.
    pub at_unix_seconds: i64,
    /// The offset from UTC from then on, in seconds, east of UTC above zero.
    pub offset_seconds: i32,
}

impl TimeZoneOffsets {
    /// UTC, whose offset is zero and never changes.
    #[must_use]
    pub fn utc() -> Self {
        Self {
            first_offset_seconds: 0,
            changes: Arc::new([]),
        }
    }
}
