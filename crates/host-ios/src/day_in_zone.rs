use std::time::Duration;

use host_contract::DaysSinceEpoch;

const SECONDS_IN_A_DAY: u32 = 86_400;
const SECONDS_FROM_MIDNIGHT_TO_NOON: u32 = SECONDS_IN_A_DAY / 2;
const DAYS_FROM_YEAR_1_TO_1970: i32 = 719_162;

/// The time of noon on `day` in a zone, in seconds since the start of 1970 in UTC.
///
/// `offset_seconds_at` gives the zone's offset from UTC at such a time, in seconds, east of UTC above zero. No zone's
/// clocks change at noon.
pub fn noon_of_day(day: DaysSinceEpoch, offset_seconds_at: impl Fn(f64) -> i32) -> f64 {
    let noon_in_utc = f64::from(day.0).mul_add(
        f64::from(SECONDS_IN_A_DAY),
        f64::from(SECONDS_FROM_MIDNIGHT_TO_NOON),
    );
    let near = noon_in_utc - f64::from(offset_seconds_at(noon_in_utc));
    noon_in_utc - f64::from(offset_seconds_at(near))
}

/// The day it is at `since_1970`, in seconds, in the zone whose offset from UTC `offset_seconds_at` gives, as
/// [`noon_of_day`] takes it. A time before year 1 is year 1's first day, the first a date picker shows.
pub fn day_at(since_1970: f64, offset_seconds_at: impl Fn(f64) -> i32) -> DaysSinceEpoch {
    let on_the_clock = since_1970 + f64::from(offset_seconds_at(since_1970));
    let since_year_1 =
        f64::from(DAYS_FROM_YEAR_1_TO_1970).mul_add(f64::from(SECONDS_IN_A_DAY), on_the_clock);
    let days_since_year_1 = Duration::try_from_secs_f64(since_year_1)
        .unwrap_or_default()
        .as_secs()
        / u64::from(SECONDS_IN_A_DAY);
    let days_since_year_1 = i32::try_from(days_since_year_1).unwrap_or(i32::MAX);
    DaysSinceEpoch(days_since_year_1 - DAYS_FROM_YEAR_1_TO_1970)
}
