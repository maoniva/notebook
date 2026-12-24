use notebook_model::{
    LocalTime, Time, TimeZone, TimeZoneChange, date_and_time_words, date_with_year_words,
    how_long_ago_words, note_date_words, time_or_day_words, written_day_with_year_words,
    written_day_words,
};

const HOUR: i64 = 3_600;
const NOON_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_348_800_000);
const NINE_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_338_000_000);
const TEN_AT_NIGHT_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_384_800_000);
const TWO_IN_THE_MORNING_22_NOVEMBER_2026: Time = Time::from_unix_millis(1_795_312_800_000);
const SECOND_SUNDAY_OF_MARCH_2026_AT_SEVEN: Time = Time::from_unix_millis(1_772_953_200_000);

fn new_york() -> TimeZone {
    TimeZone::new(
        -5 * HOUR,
        vec![
            TimeZoneChange {
                at: SECOND_SUNDAY_OF_MARCH_2026_AT_SEVEN,
                offset_seconds: -4 * HOUR,
            },
            TimeZoneChange {
                at: Time::from_unix_millis(1_793_512_800_000),
                offset_seconds: -5 * HOUR,
            },
        ],
    )
}

fn tokyo() -> TimeZone {
    TimeZone::new(9 * HOUR, Vec::new())
}

const fn seconds_after(time: Time, seconds: i64) -> Time {
    Time::from_unix_millis(time.unix_millis() + seconds * 1000)
}

const fn local(day: i32, hour: u8, minute: u8) -> LocalTime {
    LocalTime { day, hour, minute }
}

#[test]
fn a_late_evening_in_utc_is_the_same_evening_west_and_the_next_morning_east() {
    let times = [&TimeZone::UTC, &new_york(), &tokyo()]
        .map(|zone| zone.local_time(TEN_AT_NIGHT_22_NOVEMBER_2026));
    assert_eq!(
        times,
        [
            local(20_779, 22, 0),
            local(20_779, 17, 0),
            local(20_780, 7, 0)
        ]
    );
}

#[test]
fn an_early_morning_in_utc_is_the_evening_before_west_and_the_same_morning_east() {
    let times = [&TimeZone::UTC, &new_york(), &tokyo()]
        .map(|zone| zone.local_time(TWO_IN_THE_MORNING_22_NOVEMBER_2026));
    assert_eq!(
        times,
        [
            local(20_779, 2, 0),
            local(20_778, 21, 0),
            local(20_779, 11, 0)
        ]
    );
}

#[test]
fn the_hour_moves_on_by_two_across_the_change_to_summer_time() {
    let zone = new_york();
    let just_before = zone.local_time(seconds_after(SECOND_SUNDAY_OF_MARCH_2026_AT_SEVEN, -60));
    let at_the_change = zone.local_time(SECOND_SUNDAY_OF_MARCH_2026_AT_SEVEN);
    assert_eq!(just_before, local(20_520, 1, 59));
    assert_eq!(at_the_change, local(20_520, 3, 0));
}

#[test]
fn a_time_is_written_in_the_zone() {
    assert_eq!(
        [&TimeZone::UTC, &new_york(), &tokyo()]
            .map(|zone| date_with_year_words(TEN_AT_NIGHT_22_NOVEMBER_2026, zone)),
        [
            "Nov 22, 2026 at 10:00 PM",
            "Nov 22, 2026 at 5:00 PM",
            "Nov 23, 2026 at 7:00 AM",
        ]
    );
    let new_year_in_utc = Time::from_unix_millis(1_767_225_600_000);
    assert_eq!(
        date_and_time_words(new_year_in_utc, NOON_22_NOVEMBER_2026, &new_york()),
        "Dec 31, 2025 at 7:00 PM"
    );
}

#[test]
fn a_written_day_reads_the_same_in_every_zone() {
    let first_of_march_2024 = 19_783;
    let words = [&TimeZone::UTC, &new_york(), &tokyo()]
        .map(|zone| written_day_words(first_of_march_2024, NOON_22_NOVEMBER_2026, zone));
    assert_eq!(words, ["Mar 1, 2024", "Mar 1, 2024", "Mar 1, 2024"]);
    let today = 20_779;
    let words = [&TimeZone::UTC, &new_york(), &tokyo()]
        .map(|zone| written_day_words(today, NOON_22_NOVEMBER_2026, zone));
    assert_eq!(words, ["Nov 22", "Nov 22", "Nov 22"]);
    assert_eq!(written_day_with_year_words(today), "Nov 22, 2026");
}

#[test]
fn the_hour_goes_back_by_one_across_the_change_back_from_summer_time() {
    let zone = new_york();
    let first_sunday_of_november_2026_at_six = Time::from_unix_millis(1_793_512_800_000);
    let just_before = zone.local_time(seconds_after(first_sunday_of_november_2026_at_six, -60));
    let at_the_change = zone.local_time(first_sunday_of_november_2026_at_six);
    assert_eq!(just_before, local(20_758, 1, 59));
    assert_eq!(at_the_change, local(20_758, 1, 0));
}

#[test]
fn a_time_before_1970_reads_its_day_and_hour() {
    let moon_landing = Time::from_unix_millis(-14_182_980_000);
    assert_eq!(TimeZone::UTC.local_time(moon_landing), local(-165, 20, 17));
    assert_eq!(
        date_with_year_words(moon_landing, &new_york()),
        "Jul 20, 1969 at 3:17 PM"
    );
}

#[test]
fn today_is_counted_in_the_zone() {
    let words = [&TimeZone::UTC, &new_york(), &tokyo()].map(|zone| {
        time_or_day_words(
            TWO_IN_THE_MORNING_22_NOVEMBER_2026,
            TEN_AT_NIGHT_22_NOVEMBER_2026,
            zone,
        )
    });
    assert_eq!(words, ["2:00 AM", "Nov 21", "Nov 22"]);
}

const fn hours_before_noon(hours: i64) -> Time {
    seconds_after(NOON_22_NOVEMBER_2026, -hours * HOUR)
}

#[test]
fn the_time_of_today_reads_as_a_time_in_utc() {
    let words = [
        NOON_22_NOVEMBER_2026,
        hours_before_noon(12),
        seconds_after(NOON_22_NOVEMBER_2026, 13_500),
    ]
    .map(|time| time_or_day_words(time, NOON_22_NOVEMBER_2026, &TimeZone::UTC));
    assert_eq!(words, ["12:00 PM", "12:00 AM", "3:45 PM"]);
}

#[test]
fn a_time_of_another_day_reads_as_its_day_with_the_year_when_it_is_not_this_year_in_utc() {
    let words = [
        hours_before_noon(13),
        Time::from_unix_millis(1_767_225_600_000),
        Time::from_unix_millis(1_767_225_599_999),
        Time::from_unix_millis(951_782_400_000),
    ]
    .map(|time| time_or_day_words(time, NOON_22_NOVEMBER_2026, &TimeZone::UTC));
    assert_eq!(words, ["Nov 21", "Jan 1", "Dec 31, 2025", "Feb 29, 2000"]);
}

#[test]
fn how_long_ago_is_in_its_largest_whole_unit() {
    let words = [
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
        365 * 86_400,
        -30,
    ]
    .map(|seconds| {
        how_long_ago_words(
            seconds_after(NINE_22_NOVEMBER_2026, -seconds),
            NINE_22_NOVEMBER_2026,
        )
    });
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
            "1 year ago",
            "Just now",
        ]
    );
}

#[test]
fn a_date_and_time_leaves_out_the_year_of_now_in_utc() {
    let words = [
        NINE_22_NOVEMBER_2026,
        Time::from_unix_millis(1_767_225_600_000),
        Time::from_unix_millis(1_767_225_599_000),
        Time::from_unix_millis(1_709_164_800_000),
    ]
    .map(|date| date_and_time_words(date, NINE_22_NOVEMBER_2026, &TimeZone::UTC));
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

#[test]
fn a_note_date_names_its_month_in_full_and_its_year() {
    assert_eq!(
        [-1, 0, 20_446, 20_779, 20_806].map(note_date_words),
        [
            "December 31, 1969",
            "January 1, 1970",
            "December 24, 2025",
            "November 22, 2026",
            "December 19, 2026",
        ]
    );
}
