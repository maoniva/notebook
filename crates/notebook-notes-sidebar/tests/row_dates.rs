use notebook_model::{Id, NoteId, NoteOrder, NoteSummary, Time, TimeZone};
use notebook_notes_sidebar::row_date_in_order;

const NOON_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_348_800_000);

const fn hours_before_noon(hours: i64) -> Time {
    Time::from_unix_millis(NOON_22_NOVEMBER_2026.unix_millis() - hours * 3_600_000)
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
        .map(|order| row_date_in_order(&note, order, NOON_22_NOVEMBER_2026, &TimeZone::UTC));
    assert_eq!(dates, ["Nov 19", "Nov 19", "10:00 AM"]);
}

#[test]
fn a_row_in_the_written_order_shows_the_written_day_when_the_note_has_one() {
    let first_of_march_2024 = 19_783;
    let note = note_with_dates(Some(first_of_march_2024));
    assert_eq!(
        row_date_in_order(
            &note,
            NoteOrder::Written,
            NOON_22_NOVEMBER_2026,
            &TimeZone::UTC
        ),
        "Mar 1, 2024"
    );
    let today = 20_779;
    let note = note_with_dates(Some(today));
    assert_eq!(
        row_date_in_order(
            &note,
            NoteOrder::Written,
            NOON_22_NOVEMBER_2026,
            &TimeZone::UTC
        ),
        "Nov 22"
    );
}
