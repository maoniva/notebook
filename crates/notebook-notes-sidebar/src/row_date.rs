use notebook_model::{NoteOrder, Time};
use notebook_store::NoteSummary;

const MILLIS_A_DAY: i64 = 86_400_000;
const MILLIS_A_MINUTE: i64 = 60_000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The date a note list row shows for `time` when it is `now`.
///
/// It is the time if it is today, the month and day if it is this year, and the month, day and year otherwise, as
/// "3:42 PM", "Nov 22" and "Nov 22, 2025". Days are counted in UTC (`docs/not-yet.md`).
#[must_use]
pub fn row_date(time: Time, now: Time) -> String {
    let millis = time.unix_millis();
    let day = millis.div_euclid(MILLIS_A_DAY);
    if day == now.unix_millis().div_euclid(MILLIS_A_DAY) {
        let minutes = millis.rem_euclid(MILLIS_A_DAY) / MILLIS_A_MINUTE;
        let (hour, minute) = (minutes / 60, minutes % 60);
        let half = if hour < 12 { "AM" } else { "PM" };
        let hour_on_the_clock = match hour % 12 {
            0 => 12,
            other => other,
        };
        return format!("{hour_on_the_clock}:{minute:02} {half}");
    }
    day_date(day, now)
}

/// The date a note list row shows for `note` in `note_order` when it is `now`.
///
/// It is its written day in the written order when it has one, as "Nov 22" or "Nov 22, 2025", and otherwise
/// [`row_date`] of the time that places it: its created time in the written and created orders and its modified time
/// in the modified order.
#[must_use]
pub fn row_date_in_order(note: &NoteSummary, note_order: NoteOrder, now: Time) -> String {
    match (note_order, note.written) {
        (NoteOrder::Written, Some(day)) => day_date(i64::from(day), now),
        (NoteOrder::Written | NoteOrder::Created, _) => row_date(note.created, now),
        (NoteOrder::Modified, _) => row_date(note.modified, now),
    }
}

fn day_date(day: i64, now: Time) -> String {
    let (year, month, day_of_month) = civil_date(day);
    let month_word = MONTHS[usize::try_from(month - 1).unwrap_or(0)];
    if year == civil_date(now.unix_millis().div_euclid(MILLIS_A_DAY)).0 {
        format!("{month_word} {day_of_month}")
    } else {
        format!("{month_word} {day_of_month}, {year}")
    }
}

const fn civil_date(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day_of_month)
}
