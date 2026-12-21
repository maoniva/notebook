use host_contract::{TimeZoneOffsetChange, TimeZoneOffsets};
use host_shared::zone_file::{ZoneFileProblem, time_zone_offsets_from_zone_file};

const EASTERN_STANDARD: i32 = -18_000;
const EASTERN_SUMMER: i32 = -14_400;
const SYDNEY_STANDARD: i32 = 36_000;
const SYDNEY_SUMMER: i32 = 39_600;
const JAPAN_STANDARD: i32 = 32_400;

fn zone_file_bytes(file_name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/zone-files")
        .join(file_name);
    std::fs::read(path).expect("the zone file is there")
}

fn offsets_of(file_name: &str) -> TimeZoneOffsets {
    time_zone_offsets_from_zone_file(&zone_file_bytes(file_name)).expect("the zone file reads")
}

fn version_2_zone_file(
    first_offset: Option<i32>,
    changes: &[TimeZoneOffsetChange],
    footer: &str,
) -> Vec<u8> {
    let mut offsets: Vec<i32> = first_offset.into_iter().collect();
    for listed in changes {
        if !offsets.contains(&listed.offset_seconds) {
            offsets.push(listed.offset_seconds);
        }
    }
    let header = |changes: usize, time_types: usize| {
        let mut header = b"TZif2".to_vec();
        header.extend([0; 15]);
        for count in [0, 0, 0, changes, time_types, 0] {
            header.extend(u32::try_from(count).expect("a small count").to_be_bytes());
        }
        header
    };
    let mut bytes = header(0, 0);
    bytes.extend(header(changes.len(), offsets.len()));
    for listed in changes {
        bytes.extend(listed.at_unix_seconds.to_be_bytes());
    }
    for listed in changes {
        let time_type = offsets
            .iter()
            .position(|kept| *kept == listed.offset_seconds)
            .expect("kept");
        bytes.push(u8::try_from(time_type).expect("few offsets"));
    }
    for offset in &offsets {
        bytes.extend(offset.to_be_bytes());
        bytes.extend([0, 0]);
    }
    bytes.push(b'\n');
    bytes.extend(footer.as_bytes());
    bytes.push(b'\n');
    bytes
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

    assert_eq!(tokyo.first_offset_seconds, JAPAN_STANDARD);
    assert_eq!(tokyo.changes.len(), 0);
}

#[test]
fn utc_is_the_zone_with_no_offset() {
    assert_eq!(offsets_of("UTC"), TimeZoneOffsets::utc());
}

#[test]
fn a_file_whose_listed_changes_stop_before_1970_takes_the_offset_at_1970_from_its_footer_rule() {
    let file = version_2_zone_file(
        Some(EASTERN_STANDARD),
        &[change(-622_839_600, EASTERN_SUMMER)],
        "EST5EDT,M3.2.0,M11.1.0",
    );

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.first_offset_seconds, EASTERN_STANDARD);
    assert_eq!(offsets.changes.len(), 260);
    assert_eq!(offsets.changes[0], change(5_727_600, EASTERN_SUMMER));
}

#[test]
fn a_southern_rule_in_summer_time_on_new_year_1970_starts_on_summer_time() {
    let file = version_2_zone_file(
        Some(SYDNEY_STANDARD),
        &[change(-1_000_000_000, SYDNEY_STANDARD)],
        "AEST-10AEDT,M10.1.0,M4.1.0/3",
    );

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.first_offset_seconds, SYDNEY_SUMMER);
    assert_eq!(offsets.changes[0], change(8_092_800, SYDNEY_STANDARD));
}

#[test]
fn a_footer_rule_carries_on_from_1970_whatever_time_the_listed_change_is_at() {
    for (listed_time, changes_carried_on) in [(-(1_i64 << 59), 260), (i64::MIN, 260), (i64::MAX, 0)]
    {
        let file = version_2_zone_file(
            Some(EASTERN_STANDARD),
            &[change(listed_time, EASTERN_STANDARD)],
            "EST5EDT,M3.2.0,M11.1.0",
        );

        let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

        assert_eq!(
            offsets.first_offset_seconds, EASTERN_STANDARD,
            "{listed_time}"
        );
        assert_eq!(offsets.changes.len(), changes_carried_on, "{listed_time}");
    }
}

#[test]
fn a_footer_rule_kept_in_summer_time_all_year_changes_nothing() {
    let file = version_2_zone_file(Some(EASTERN_SUMMER), &[], "XXX3EDT4,0/0,J365/23");

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.first_offset_seconds, EASTERN_SUMMER);
    assert_eq!(offsets.changes.len(), 0);
}

#[test]
fn a_footer_rule_reads_a_name_in_angle_brackets() {
    let file = version_2_zone_file(Some(0), &[], "<+03>-3");

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.first_offset_seconds, 10_800);
}

#[test]
fn a_footer_rule_reads_days_with_and_without_the_leap_day() {
    let file = version_2_zone_file(Some(0), &[], "AAA0BBB,J60/0,300/0");

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(
        offsets.changes[..2],
        [change(5_097_600, 3_600), change(25_916_400, 0)]
    );
}

#[test]
fn a_footer_rule_whose_changes_cross_a_new_year_keeps_them() {
    let late = version_2_zone_file(Some(0), &[], "AAA0BBB,J365/30,J100");
    let early = version_2_zone_file(Some(0), &[], "AAA0BBB,J1/-30,J200");

    let late = time_zone_offsets_from_zone_file(&late).expect("the zone file reads");
    let early = time_zone_offsets_from_zone_file(&early).expect("the zone file reads");

    assert_eq!(
        late.changes[..2],
        [change(21_600, 3_600), change(8_557_200, 0)]
    );
    assert_eq!(early.changes.last(), Some(&change(4_102_336_800, 3_600)));
}

#[test]
fn a_footer_rule_whose_1969_changes_both_fall_after_the_new_year_takes_the_offset_at_1970_from_1968()
 {
    let file = version_2_zone_file(Some(0), &[], "AAA0BBB,J365/167,J364/167");

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.first_offset_seconds, 3_600);
}

#[test]
fn of_two_listed_changes_at_one_time_the_later_holds() {
    let file = version_2_zone_file(
        Some(0),
        &[
            change(1_000, 3_600),
            change(2_000, 7_200),
            change(2_000, 3_600),
        ],
        "",
    );

    let offsets = time_zone_offsets_from_zone_file(&file).expect("the zone file reads");

    assert_eq!(offsets.changes[..], [change(1_000, 3_600)]);
}

#[test]
fn a_footer_rule_with_hours_or_days_out_of_range_does_not_read() {
    for footer in [
        "EST999999999",
        "XXX-2147483647",
        "<X>999999",
        "EST5EDT,M3.2.0/596524,M11.1.0",
        "EST5EDT,M3.2.0/999999,M11.1.0",
        "EST5EDT,J0,J365",
        "EST5EDT,J1,J366",
        "EST5EDT,0,366",
        "EST5EDT,M13.1.0,M11.1.0",
    ] {
        assert_eq!(
            time_zone_offsets_from_zone_file(&version_2_zone_file(Some(0), &[], footer)),
            Err(ZoneFileProblem::FooterRuleDoesNotRead),
            "{footer}"
        );
    }
}

#[test]
fn a_file_that_is_not_a_zone_file_does_not_read() {
    assert_eq!(
        time_zone_offsets_from_zone_file(b"not a zone file"),
        Err(ZoneFileProblem::NotAZoneFile)
    );
}

#[test]
fn a_zone_file_cut_short_does_not_read() {
    let new_york = zone_file_bytes("America-New_York");
    let footer_start = new_york.len() - b"\nEST5EDT,M3.2.0,M11.1.0\n".len();

    for cut in [200, footer_start, footer_start + 4] {
        assert_eq!(
            time_zone_offsets_from_zone_file(&new_york[..cut]),
            Err(ZoneFileProblem::CutShort),
            "cut at {cut}"
        );
    }
}

#[test]
fn a_change_to_an_offset_the_file_does_not_hold_does_not_read() {
    let mut file = version_2_zone_file(Some(0), &[change(1_000, 3_600)], "");
    file[96] = 7;

    assert_eq!(
        time_zone_offsets_from_zone_file(&file),
        Err(ZoneFileProblem::NoSuchOffset)
    );
}

#[test]
fn a_file_that_names_no_offset_does_not_read_whatever_its_footer() {
    for footer in ["", "AAA-3"] {
        assert_eq!(
            time_zone_offsets_from_zone_file(&version_2_zone_file(None, &[], footer)),
            Err(ZoneFileProblem::NoSuchOffset),
            "{footer}"
        );
    }
}
