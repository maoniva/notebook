use notebook_model::Time;
use notebook_notes_sidebar::row_date;

const NOON_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_348_800_000);

const fn hours_before_noon(hours: i64) -> Time {
    Time::from_unix_millis(NOON_22_NOVEMBER_2026.unix_millis() - hours * 3_600_000)
}

#[test]
fn a_row_shows_the_time_of_a_note_from_today() {
    assert_eq!(
        row_date(NOON_22_NOVEMBER_2026, NOON_22_NOVEMBER_2026),
        "12:00 PM"
    );
    assert_eq!(
        row_date(hours_before_noon(12), NOON_22_NOVEMBER_2026),
        "12:00 AM"
    );
    let quarter_to_four = Time::from_unix_millis(NOON_22_NOVEMBER_2026.unix_millis() + 13_500_000);
    assert_eq!(row_date(quarter_to_four, NOON_22_NOVEMBER_2026), "3:45 PM");
}

#[test]
fn a_row_shows_the_month_and_day_of_a_note_from_this_year() {
    assert_eq!(
        row_date(hours_before_noon(13), NOON_22_NOVEMBER_2026),
        "Nov 21"
    );
    let first_of_january = Time::from_unix_millis(1_767_225_600_000);
    assert_eq!(row_date(first_of_january, NOON_22_NOVEMBER_2026), "Jan 1");
}

#[test]
fn a_row_shows_the_year_of_a_note_from_another_year() {
    let last_day_of_2025 = Time::from_unix_millis(1_767_225_599_999);
    assert_eq!(
        row_date(last_day_of_2025, NOON_22_NOVEMBER_2026),
        "Dec 31, 2025"
    );
    let leap_day = Time::from_unix_millis(951_782_400_000);
    assert_eq!(row_date(leap_day, NOON_22_NOVEMBER_2026), "Feb 29, 2000");
}
