use notebook_editor::DatesRead;
use notebook_info_sidebar::date_words;
use notebook_model::{Time, TimeZone};

const NOW: Time = Time::from_unix_millis(1_795_338_000_000);

const fn before_now(seconds: i64) -> Time {
    Time::from_unix_millis(NOW.unix_millis() - seconds * 1000)
}

#[test]
fn a_relative_date_says_how_long_ago_in_its_largest_whole_unit() {
    let words: Vec<String> = [
        0,
        59,
        60,
        3_599,
        3_600,
        86_399,
        86_400,
        2 * 86_400,
        7 * 86_400,
        30 * 86_400,
        3 * 30 * 86_400,
        365 * 86_400,
        2 * 365 * 86_400,
        -30,
    ]
    .into_iter()
    .map(|seconds| {
        date_words(
            before_now(seconds),
            NOW,
            &TimeZone::UTC,
            DatesRead::Relative,
        )
    })
    .collect();
    assert_eq!(
        words,
        [
            "Just now",
            "Just now",
            "1m ago",
            "59m ago",
            "1h ago",
            "23h ago",
            "1 day ago",
            "2 days ago",
            "1 week ago",
            "1 month ago",
            "3 months ago",
            "1 year ago",
            "2 years ago",
            "Just now",
        ]
    );
}

#[test]
fn a_full_date_leaves_out_the_year_of_now() {
    let words: Vec<String> = [
        NOW,
        Time::from_unix_millis(1_767_225_600_000),
        Time::from_unix_millis(1_767_225_599_000),
        Time::from_unix_millis(1_709_164_800_000),
    ]
    .into_iter()
    .map(|date| date_words(date, NOW, &TimeZone::UTC, DatesRead::Full))
    .collect();
    assert_eq!(
        words,
        [
            "Nov 22, 9:00 AM",
            "Jan 1, 12:00 AM",
            "Dec 31, 2025 at 11:59 PM",
            "Feb 29, 2024 at 12:00 AM",
        ]
    );
}
