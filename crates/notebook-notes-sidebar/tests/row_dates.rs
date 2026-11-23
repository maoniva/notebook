use notebook_model::{Id, NoteId, NoteOrder, Time};
use notebook_notes_sidebar::{row_date, row_date_in_order};
use notebook_store::NoteSummary;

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

const fn note_with_dates(written: Option<i32>) -> NoteSummary {
    NoteSummary {
        id: NoteId::new(Id::from_bytes([1; 16])),
        created: hours_before_noon(24 * 3),
        modified: hours_before_noon(2),
        written,
        block_count: 1,
        text_bytes: 0,
        large_heading_count: 0,
        small_heading_count: 0,
        height: None,
        preview: None,
    }
}

#[test]
fn a_row_shows_the_date_of_the_note_order() {
    let note = note_with_dates(None);
    let dates = [NoteOrder::Written, NoteOrder::Created, NoteOrder::Modified]
        .map(|order| row_date_in_order(&note, order, NOON_22_NOVEMBER_2026));
    assert_eq!(dates, ["Nov 19", "Nov 19", "10:00 AM"]);
}

#[test]
fn a_row_in_the_written_order_shows_the_written_day_when_the_note_has_one() {
    let first_of_march_2024 = 19_783;
    let note = note_with_dates(Some(first_of_march_2024));
    assert_eq!(
        row_date_in_order(&note, NoteOrder::Written, NOON_22_NOVEMBER_2026),
        "Mar 1, 2024"
    );
    let today = 20_779;
    let note = note_with_dates(Some(today));
    assert_eq!(
        row_date_in_order(&note, NoteOrder::Written, NOON_22_NOVEMBER_2026),
        "Nov 22"
    );
}
