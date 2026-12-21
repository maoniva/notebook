use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};
use host_shared::zone_walk::{WalkedZone, time_zone_offsets_from_walk};

const EASTERN_STANDARD: i32 = -18_000;
const EASTERN_SUMMER: i32 = -14_400;
const JAPAN_STANDARD: i32 = 32_400;
const START_OF_2100: i64 = 4_102_444_800;

struct ListedZone {
    first_offset_seconds: i32,
    changes: Vec<TimeZoneOffsetChange>,
}

impl WalkedZone for ListedZone {
    fn offset_seconds_at(&self, at_unix_seconds: i64) -> i32 {
        self.changes
            .iter()
            .take_while(|change| change.at_unix_seconds <= at_unix_seconds)
            .last()
            .map_or(self.first_offset_seconds, |change| change.offset_seconds)
    }

    fn next_change_after(&self, at_unix_seconds: i64) -> Option<i64> {
        self.changes
            .iter()
            .map(|change| change.at_unix_seconds)
            .find(|at| *at > at_unix_seconds)
    }
}

struct StuckZone;

impl WalkedZone for StuckZone {
    fn offset_seconds_at(&self, at_unix_seconds: i64) -> i32 {
        if at_unix_seconds < 1_000 {
            EASTERN_STANDARD
        } else {
            EASTERN_SUMMER
        }
    }

    fn next_change_after(&self, _at_unix_seconds: i64) -> Option<i64> {
        Some(1_000)
    }
}

const fn change(at_unix_seconds: i64, offset_seconds: i32) -> TimeZoneOffsetChange {
    TimeZoneOffsetChange {
        at_unix_seconds,
        offset_seconds,
    }
}

fn offsets(first_offset_seconds: i32, changes: &[TimeZoneOffsetChange]) -> TimeZoneOffsets {
    TimeZoneOffsets {
        first_offset_seconds,
        changes: changes.into(),
    }
}

#[test]
fn a_zone_with_summer_time_gives_each_change_and_the_offset_after_it() {
    let new_york_2021 = ListedZone {
        first_offset_seconds: EASTERN_STANDARD,
        changes: vec![
            change(1_615_705_200, EASTERN_SUMMER),
            change(1_636_264_800, EASTERN_STANDARD),
        ],
    };

    assert_eq!(
        time_zone_offsets_from_walk(&new_york_2021),
        offsets(
            EASTERN_STANDARD,
            &[
                change(1_615_705_200, EASTERN_SUMMER),
                change(1_636_264_800, EASTERN_STANDARD),
            ],
        ),
    );
}

#[test]
fn a_zone_that_never_changes_gives_its_offset_and_no_changes() {
    let tokyo = ListedZone {
        first_offset_seconds: JAPAN_STANDARD,
        changes: Vec::new(),
    };

    assert_eq!(
        time_zone_offsets_from_walk(&tokyo),
        offsets(JAPAN_STANDARD, &[])
    );
}

#[test]
fn the_offset_at_the_start_of_1970_is_the_first_offset() {
    let changed_before_1970 = ListedZone {
        first_offset_seconds: EASTERN_STANDARD,
        changes: vec![
            change(-100_000, EASTERN_SUMMER),
            change(9_972_000, EASTERN_STANDARD),
        ],
    };

    assert_eq!(
        time_zone_offsets_from_walk(&changed_before_1970),
        offsets(EASTERN_SUMMER, &[change(9_972_000, EASTERN_STANDARD)]),
    );
}

#[test]
fn a_change_to_the_same_offset_is_left_out() {
    let renamed = ListedZone {
        first_offset_seconds: EASTERN_STANDARD,
        changes: vec![
            change(500_000_000, EASTERN_STANDARD),
            change(1_615_705_200, EASTERN_SUMMER),
        ],
    };

    assert_eq!(
        time_zone_offsets_from_walk(&renamed),
        offsets(EASTERN_STANDARD, &[change(1_615_705_200, EASTERN_SUMMER)]),
    );
}

#[test]
fn changes_from_the_start_of_2100_on_are_left_out() {
    let changes_around_2100 = ListedZone {
        first_offset_seconds: EASTERN_STANDARD,
        changes: vec![
            change(START_OF_2100 - 1, EASTERN_SUMMER),
            change(START_OF_2100, EASTERN_STANDARD),
            change(START_OF_2100 + 3_600, EASTERN_SUMMER),
        ],
    };

    assert_eq!(
        time_zone_offsets_from_walk(&changes_around_2100),
        offsets(
            EASTERN_STANDARD,
            &[change(START_OF_2100 - 1, EASTERN_SUMMER)]
        ),
    );
}

#[test]
fn a_walk_that_does_not_move_on_ends_at_the_change_it_repeats() {
    assert_eq!(
        time_zone_offsets_from_walk(&StuckZone),
        offsets(EASTERN_STANDARD, &[change(1_000, EASTERN_SUMMER)]),
    );
}
