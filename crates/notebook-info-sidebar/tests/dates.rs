use notebook_editor::DatesRead;
use notebook_info_sidebar::date_words;
use notebook_model::{Time, TimeZone};

const NOW: Time = Time::from_unix_millis(1_795_338_000_000);

#[test]
fn a_date_reads_as_how_long_ago_or_in_full_as_the_dates_read() {
    let three_days_ago = Time::from_unix_millis(NOW.unix_millis() - 3 * 86_400_000);
    let words = [DatesRead::Relative, DatesRead::Full]
        .map(|read| date_words(three_days_ago, NOW, &TimeZone::UTC, read));
    assert_eq!(words, ["3 days ago", "Nov 19, 9:00 AM"]);
}
