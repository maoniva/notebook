use host_apple::system_time_zone_offsets;
use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};

const APRIL_26_1970_AT_7_AM_UTC: i64 = 9_961_200;
const MARCH_8_2026_AT_7_AM_UTC: i64 = 1_772_953_200;
const START_OF_2026_UTC: i64 = 1_767_225_600;
const START_OF_2027_UTC: i64 = 1_798_761_600;
const NOVEMBER_1_2026_AT_6_AM_UTC: i64 = 1_793_512_800;

fn offsets_once_the_system_is_set_to(zone_name: &str) -> TimeZoneOffsets {
    // SAFETY: `cargo-nextest` runs each test in a process of its own, and nothing else in it reads the environment
    // meanwhile: these tests start no thread, run loop or queue, and an earlier walk of Foundation's zone has
    // returned, since it runs on this thread alone.
    unsafe { std::env::set_var("TZ", zone_name) };
    system_time_zone_offsets()
}

#[test]
fn a_zone_with_summer_time_gives_each_change_to_and_from_it() {
    let new_york = offsets_once_the_system_is_set_to("America/New_York");
    assert_eq!(new_york.first_offset_seconds, -18_000);
    assert_eq!(
        new_york.changes.first(),
        Some(&TimeZoneOffsetChange {
            at_unix_seconds: APRIL_26_1970_AT_7_AM_UTC,
            offset_seconds: -14_400,
        })
    );
    let changes_in_2026: Vec<_> = new_york
        .changes
        .iter()
        .filter(|change| (START_OF_2026_UTC..START_OF_2027_UTC).contains(&change.at_unix_seconds))
        .copied()
        .collect();
    assert_eq!(
        changes_in_2026,
        [
            TimeZoneOffsetChange {
                at_unix_seconds: MARCH_8_2026_AT_7_AM_UTC,
                offset_seconds: -14_400,
            },
            TimeZoneOffsetChange {
                at_unix_seconds: NOVEMBER_1_2026_AT_6_AM_UTC,
                offset_seconds: -18_000,
            },
        ]
    );
}

#[test]
fn the_offsets_follow_the_systems_zone_when_it_changes() {
    let new_york = offsets_once_the_system_is_set_to("America/New_York");
    assert_eq!(new_york.first_offset_seconds, -18_000);
    assert_eq!(
        offsets_once_the_system_is_set_to("Asia/Tokyo"),
        TimeZoneOffsets {
            first_offset_seconds: 32_400,
            changes: [].into(),
        }
    );
}
