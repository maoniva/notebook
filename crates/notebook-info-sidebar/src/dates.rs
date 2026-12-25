use notebook_editor::DatesRead;
use notebook_model::{Time, TimeZone, date_and_time_words, how_long_ago_words};

/// `date` in words at `now` in `zone`, as how long ago or in full.
///
/// How long ago is in its largest whole unit, such as "5m ago" or "3 days ago". In full, it is such as
/// "Nov 22, 9:00 AM", with the year when it is not the year of `now`.
#[must_use]
pub fn date_words(date: Time, now: Time, zone: &TimeZone, read: DatesRead) -> String {
    match read {
        DatesRead::Relative => how_long_ago_words(date, now),
        DatesRead::Full => date_and_time_words(date, now, zone),
    }
}
