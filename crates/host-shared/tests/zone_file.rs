use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};
use host_shared::zone_file::{ZoneFileProblem, time_zone_offsets_from_zone_file};

const EASTERN_STANDARD: i32 = -5 * 3600;
const EASTERN_SUMMER: i32 = -4 * 3600;
const SYDNEY_STANDARD: i32 = 10 * 3600;
const SYDNEY_SUMMER: i32 = 11 * 3600;

fn offsets_of(file_name: &str) -> TimeZoneOffsets {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/zone-files")
        .join(file_name);
    let bytes = std::fs::read(path).expect("the zone file is there");
    time_zone_offsets_from_zone_file(&bytes).expect("the zone file reads")
}

const fn change(at_unix_seconds: i64, offset_seconds: i32) -> TimeZoneOffsetChange {
    TimeZoneOffsetChange {
        at_unix_seconds,
        offset_seconds,
    }
}

#[test]
fn new_york_starts_1970_on_standard_time_and_changes_twice_a_year_from_its_listed_changes() {
    let new_york = offsets_of("America-New_York");

    assert_eq!(new_york.first_offset_seconds, EASTERN_STANDARD);
    assert_eq!(
        new_york.changes[..2],
        [
            change(9_961_200, EASTERN_SUMMER),
            change(25_682_400, EASTERN_STANDARD)
        ]
    );
    assert!(
        new_york
            .changes
            .contains(&change(1_772_953_200, EASTERN_SUMMER))
    );
    assert!(
        new_york
            .changes
            .contains(&change(1_793_512_800, EASTERN_STANDARD))
    );
}

#[test]
fn new_york_carries_its_footer_rule_on_past_the_listed_changes_to_2100() {
    let new_york = offsets_of("America-New_York");

    assert_eq!(new_york.changes.len(), 260);
    assert!(
        new_york
            .changes
            .contains(&change(2_152_162_800, EASTERN_SUMMER))
    );
    assert_eq!(
        new_york.changes[258..],
        [
            change(4_076_636_400, EASTERN_SUMMER),
            change(4_097_196_000, EASTERN_STANDARD)
        ]
    );
}

#[test]
fn sydney_whose_summer_spans_the_new_year_changes_in_october_and_april() {
    let sydney = offsets_of("Australia-Sydney");

    assert_eq!(sydney.first_offset_seconds, SYDNEY_STANDARD);
    assert_eq!(sydney.changes[0], change(57_686_400, SYDNEY_SUMMER));
    assert_eq!(
        sydney.changes[sydney.changes.len() - 2..],
        [
            change(4_079_001_600, SYDNEY_STANDARD),
            change(4_094_726_400, SYDNEY_SUMMER)
        ]
    );
}

#[test]
fn tokyo_has_had_no_summer_time_since_1970() {
    let tokyo = offsets_of("Asia-Tokyo");

    assert_eq!(tokyo.first_offset_seconds, 9 * 3600);
    assert_eq!(tokyo.changes.len(), 0);
}

#[test]
fn utc_is_the_zone_with_no_offset() {
    assert_eq!(offsets_of("UTC"), TimeZoneOffsets::utc());
}

#[test]
fn a_file_that_is_not_a_zone_file_does_not_read() {
    assert_eq!(
        time_zone_offsets_from_zone_file(b"not a zone file"),
        Err(ZoneFileProblem::NotAZoneFile)
    );
    let new_york = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/zone-files/America-New_York"),
    )
    .expect("the zone file is there");
    assert_eq!(
        time_zone_offsets_from_zone_file(&new_york[..200]),
        Err(ZoneFileProblem::CutShort)
    );
}
