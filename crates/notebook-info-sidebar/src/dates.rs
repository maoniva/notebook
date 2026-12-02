use notebook_editor::DatesRead;
use notebook_model::Time;

const SECONDS_IN_A_MINUTE: i64 = 60;
const SECONDS_IN_AN_HOUR: i64 = 3_600;
const SECONDS_IN_A_DAY: i64 = 86_400;
const LONG_UNITS: [(i64, &str); 4] = [
    (365 * SECONDS_IN_A_DAY, "year"),
    (30 * SECONDS_IN_A_DAY, "month"),
    (7 * SECONDS_IN_A_DAY, "week"),
    (SECONDS_IN_A_DAY, "day"),
];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `date` in words at `now`, as how long ago or in full.
///
/// How long ago is in its largest whole unit, such as "5m ago" or "3 days ago". In full, it is such as
/// "Nov 22, 9:00 AM", with the year when it is not the year of `now`, in UTC (`docs/not-yet.md`).
#[must_use]
pub fn date_words(date: Time, now: Time, read: DatesRead) -> String {
    match read {
        DatesRead::Relative => how_long_ago(date, now),
        DatesRead::Full => in_full(date, now),
    }
}

/// `date` in full with its year, as "Jan 1, 2026 at 9:00 AM", in UTC (`docs/not-yet.md`).
#[must_use]
pub fn date_with_year_words(date: Time) -> String {
    let moment = civil_moment_in_utc(date);
    format!(
        "{} {}, {} at {}",
        month_short_name(moment.month),
        moment.day,
        moment.year,
        time_words(&moment)
    )
}

/// A written day, as days since the Unix epoch, as "Dec 20", with its year when it is not the year of `now`, as
/// "Dec 20, 2025", or with its year always when `with_year`.
#[must_use]
pub fn written_day_words(day: i32, now: Time, with_year: bool) -> String {
    let moment = civil_moment_in_utc(Time::from_unix_millis(
        i64::from(day) * SECONDS_IN_A_DAY * 1000,
    ));
    let month = month_short_name(moment.month);
    if with_year || moment.year != civil_moment_in_utc(now).year {
        format!("{month} {}, {}", moment.day, moment.year)
    } else {
        format!("{month} {}", moment.day)
    }
}

fn month_short_name(month: i64) -> &'static str {
    MONTHS[usize::try_from(month - 1).unwrap_or(0)]
}

fn time_words(moment: &CivilMomentInUtc) -> String {
    let hour_of_twelve = match moment.hour % 12 {
        0 => 12,
        hour => hour,
    };
    let half = if moment.hour < 12 { "AM" } else { "PM" };
    format!("{hour_of_twelve}:{:02} {half}", moment.minute)
}

fn how_long_ago(date: Time, now: Time) -> String {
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

fn in_full(date: Time, now: Time) -> String {
    let moment = civil_moment_in_utc(date);
    let month = month_short_name(moment.month);
    let time = time_words(&moment);
    if moment.year == civil_moment_in_utc(now).year {
        format!("{month} {}, {time}", moment.day)
    } else {
        format!("{month} {}, {} at {time}", moment.day, moment.year)
    }
}

struct CivilMomentInUtc {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
}

fn civil_moment_in_utc(time: Time) -> CivilMomentInUtc {
    let seconds = time.unix_millis().div_euclid(1000);
    let days = seconds.div_euclid(SECONDS_IN_A_DAY);
    let second_of_day = seconds.rem_euclid(SECONDS_IN_A_DAY);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    CivilMomentInUtc {
        year: year_of_era + era * 400 + i64::from(month <= 2),
        month,
        day,
        hour: second_of_day / SECONDS_IN_AN_HOUR,
        minute: second_of_day % SECONDS_IN_AN_HOUR / SECONDS_IN_A_MINUTE,
    }
}
