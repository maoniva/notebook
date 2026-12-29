use host_contract::DaysSinceEpoch;
use host_ios::{day_at, noon_of_day};

const HOUR: f64 = 3600.0;
const THE_28_OF_DECEMBER_2026: DaysSinceEpoch = DaysSinceEpoch(20_815);
const THE_28_OF_DECEMBER_2026_AT_NOON_IN_LONDON: f64 = 1_798_459_200.0;

const fn london_in_winter(_at: f64) -> i32 {
    0
}

const fn kiritimati(_at: f64) -> i32 {
    14 * 3600
}

const fn baker_island(_at: f64) -> i32 {
    -12 * 3600
}

const CLOCKS_FORWARD_AT_MIDNIGHT_IN_SANTIAGO: f64 = 1_788_667_200.0;

const fn santiago_in_2026(at: f64) -> i32 {
    if at < CLOCKS_FORWARD_AT_MIDNIGHT_IN_SANTIAGO {
        -4 * 3600
    } else {
        -3 * 3600
    }
}

const THE_5_OF_SEPTEMBER_2026: DaysSinceEpoch = DaysSinceEpoch(20_701);
const THE_6_OF_SEPTEMBER_2026: DaysSinceEpoch = DaysSinceEpoch(20_702);

fn assert_noon(day: DaysSinceEpoch, offset_seconds_at: impl Fn(f64) -> i32, expected: f64) {
    let noon = noon_of_day(day, offset_seconds_at);
    assert!((noon - expected).abs() < 0.001, "{noon} is not {expected}");
}

#[test]
fn a_day_opens_at_its_own_noon_in_the_person_s_zone() {
    assert_noon(
        THE_28_OF_DECEMBER_2026,
        london_in_winter,
        THE_28_OF_DECEMBER_2026_AT_NOON_IN_LONDON,
    );
    assert_noon(
        THE_28_OF_DECEMBER_2026,
        kiritimati,
        14.0_f64.mul_add(-HOUR, THE_28_OF_DECEMBER_2026_AT_NOON_IN_LONDON),
    );
    assert_noon(
        THE_28_OF_DECEMBER_2026,
        baker_island,
        12.0_f64.mul_add(HOUR, THE_28_OF_DECEMBER_2026_AT_NOON_IN_LONDON),
    );
}

#[test]
fn a_time_just_before_midnight_and_one_at_midnight_are_the_days_the_person_s_zone_says() {
    let midnight_in_kiritimati = 26.0_f64.mul_add(-HOUR, THE_28_OF_DECEMBER_2026_AT_NOON_IN_LONDON);

    assert_eq!(
        day_at(midnight_in_kiritimati - 1.0, kiritimati),
        DaysSinceEpoch(20_814)
    );
    assert_eq!(
        day_at(midnight_in_kiritimati, kiritimati),
        THE_28_OF_DECEMBER_2026
    );
}

#[test]
fn a_day_whose_midnight_the_clocks_skip_begins_as_they_change() {
    assert_eq!(
        day_at(
            CLOCKS_FORWARD_AT_MIDNIGHT_IN_SANTIAGO - 1.0,
            santiago_in_2026
        ),
        THE_5_OF_SEPTEMBER_2026
    );
    assert_eq!(
        day_at(CLOCKS_FORWARD_AT_MIDNIGHT_IN_SANTIAGO, santiago_in_2026),
        THE_6_OF_SEPTEMBER_2026
    );
    assert_noon(
        THE_6_OF_SEPTEMBER_2026,
        santiago_in_2026,
        11.0_f64.mul_add(HOUR, CLOCKS_FORWARD_AT_MIDNIGHT_IN_SANTIAGO),
    );
}

#[test]
fn a_day_before_1970_is_counted_below_zero() {
    assert_noon(DaysSinceEpoch(-1), london_in_winter, -43_200.0);
    assert_eq!(day_at(-1.0, london_in_winter), DaysSinceEpoch(-1));
    assert_eq!(day_at(-86_401.0, london_in_winter), DaysSinceEpoch(-2));
}
