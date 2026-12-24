use crate::time_zone::{SECONDS_IN_A_DAY, SECONDS_IN_A_MINUTE, SECONDS_IN_AN_HOUR};
use crate::{LocalTime, Time, TimeZone};
const LONG_UNITS: [(i64, &str); 4] = [
    (365 * SECONDS_IN_A_DAY, "year"),
    (30 * SECONDS_IN_A_DAY, "month"),
    (7 * SECONDS_IN_A_DAY, "week"),
    (SECONDS_IN_A_DAY, "day"),
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT_MONTH_BYTES: usize = 3;

/// How long before `now` `date` was, in its largest whole unit, such as "Just now", "5m ago", "3h ago" or
/// "3 days ago". A date after `now` is "Just now".
#[must_use]
pub fn how_long_ago_words(date: Time, now: Time) -> String {
    let seconds = (now.unix_millis() - date.unix_millis()).max(0) / 1000;
    if seconds < SECONDS_IN_A_MINUTE {
        return "Just now".to_owned();
    }
    if seconds < SECONDS_IN_AN_HOUR {
        return format!("{}m ago", seconds / SECONDS_IN_A_MINUTE);
    }
    if seconds < SECONDS_IN_A_DAY {
        return format!("{}h ago", seconds / SECONDS_IN_AN_HOUR);
    }
    let (unit_seconds, unit) = LONG_UNITS
        .into_iter()
        .find(|(unit_seconds, _)| seconds >= *unit_seconds)
        .unwrap_or((SECONDS_IN_A_DAY, "day"));
    let count = seconds / unit_seconds;
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

/// `date` in `zone` as its day and time, such as "Nov 22, 9:00 AM", with its year when it is not the year of `now`,
/// as "Dec 31, 2025 at 11:59 PM".
#[must_use]
pub fn date_and_time_words(date: Time, now: Time, zone: &TimeZone) -> String {
    let local = zone.local_time(date);
    let date_day = CivilDay::of(local.day);
    if date_day.year == CivilDay::of(zone.day_of(now)).year {
        format!(
            "{} {}, {}",
            date_day.month_name(),
            date_day.day_of_month,
            clock_words(local)
        )
    } else {
        date_with_year_words(date, zone)
    }
}

/// `date` in `zone` with its year always, as "Jan 1, 2026 at 9:00 AM".
#[must_use]
pub fn date_with_year_words(date: Time, zone: &TimeZone) -> String {
    let local = zone.local_time(date);
    format!(
        "{} at {}",
        CivilDay::of(local.day).with_year_words(),
        clock_words(local)
    )
}

/// A written day in words, as "Dec 20", with its year when it is not the year of `now` in `zone`, as
/// "Dec 20, 2025". A written day is a day already and is not moved by `zone`.
#[must_use]
pub fn written_day_words(day: i32, now: Time, zone: &TimeZone) -> String {
    day_words(day, now, zone)
}

/// A written day in words with its year always, as "Dec 20, 2026".
#[must_use]
pub fn written_day_with_year_words(day: i32) -> String {
    CivilDay::of(day).with_year_words()
}

/// A day in words as a note date shows it, its month in full and its year always, as "December 19, 2026".
#[must_use]
pub fn note_date_words(day: i32) -> String {
    let civil_day = CivilDay::of(day);
    format!(
        "{} {}, {}",
        civil_day.whole_month_name(),
        civil_day.day_of_month,
        civil_day.year
    )
}

/// `time` in `zone` as its time alone, such as "3:42 PM", when it falls on the day of `now`, and otherwise as its
/// day, such as "Nov 22" or "Nov 22, 2025".
#[must_use]
pub fn time_or_day_words(time: Time, now: Time, zone: &TimeZone) -> String {
    let local = zone.local_time(time);
    if local.day == zone.day_of(now) {
        clock_words(local)
    } else {
        day_words(local.day, now, zone)
    }
}

fn day_words(day: i32, now: Time, zone: &TimeZone) -> String {
    let civil_day = CivilDay::of(day);
    if civil_day.year == CivilDay::of(zone.day_of(now)).year {
        format!("{} {}", civil_day.month_name(), civil_day.day_of_month)
    } else {
        civil_day.with_year_words()
    }
}

fn clock_words(local: LocalTime) -> String {
    let hour_of_twelve = match local.hour % 12 {
        0 => 12,
        hour => hour,
    };
    let half = if local.hour < 12 { "AM" } else { "PM" };
    format!("{hour_of_twelve}:{:02} {half}", local.minute)
}

struct CivilDay {
    year: i64,
    month: i64,
    day_of_month: i64,
}

impl CivilDay {
    fn of(days_since_epoch: i32) -> Self {
        let shifted = i64::from(days_since_epoch) + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let day_of_month = day_of_year - (153 * month_from_march + 2) / 5 + 1;
        let month = if month_from_march < 10 {
            month_from_march + 3
        } else {
            month_from_march - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self {
            year,
            month,
            day_of_month,
        }
    }

    fn with_year_words(&self) -> String {
        format!("{} {}, {}", self.month_name(), self.day_of_month, self.year)
    }

    fn month_name(&self) -> &'static str {
        &self.whole_month_name()[..SHORT_MONTH_BYTES]
    }

    fn whole_month_name(&self) -> &'static str {
        MONTHS[usize::try_from(self.month - 1).unwrap_or(0)]
    }
}
