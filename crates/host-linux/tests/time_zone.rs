use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use host_contract::{Appearance, HostEventKind, HostTime, TimeZoneOffsetChange, TimeZoneOffsets};
use host_linux::{SurfaceSize, TimeZoneFiles, WindowHost};
use host_test_apps::RecordingApp;

use crate::scratch_folder::empty_folder;

const AT_START: HostTime = HostTime(Duration::ZERO);
const LATER: HostTime = HostTime(Duration::from_secs(60));
const SURFACE: SurfaceSize = SurfaceSize {
    width: 800,
    height: 600,
    scale_factor: 1.0,
};
const EASTERN_STANDARD: i32 = -18_000;
const EASTERN_SUMMER: i32 = -14_400;
const JAPAN_STANDARD: i32 = 32_400;
const SUMMER_TIME_STARTS_IN_NEW_YORK_IN_2026: TimeZoneOffsetChange = TimeZoneOffsetChange {
    at_unix_seconds: 1_772_953_200,
    offset_seconds: EASTERN_SUMMER,
};
const SUMMER_TIME_ENDS_IN_NEW_YORK_IN_2026: TimeZoneOffsetChange = TimeZoneOffsetChange {
    at_unix_seconds: 1_793_512_800,
    offset_seconds: EASTERN_STANDARD,
};

fn host_shared_zone_files() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../host-shared/tests/zone-files")
}

fn time_zone_files(tz_variable: Option<&str>, local_time_file: PathBuf) -> TimeZoneFiles {
    TimeZoneFiles {
        tz_variable: tz_variable.map(OsString::from),
        local_time_file,
        zone_folder: host_shared_zone_files(),
    }
}

fn assert_is_new_york(offsets: &TimeZoneOffsets) {
    assert_eq!(offsets.first_offset_seconds, EASTERN_STANDARD);
    assert!(
        offsets
            .changes
            .contains(&SUMMER_TIME_STARTS_IN_NEW_YORK_IN_2026)
    );
    assert!(
        offsets
            .changes
            .contains(&SUMMER_TIME_ENDS_IN_NEW_YORK_IN_2026)
    );
}

fn japan() -> TimeZoneOffsets {
    TimeZoneOffsets {
        first_offset_seconds: JAPAN_STANDARD,
        changes: [].into(),
    }
}

#[test]
fn with_no_tz_variable_the_local_time_file_gives_the_zone_with_its_summer_time() {
    let offsets =
        time_zone_files(None, host_shared_zone_files().join("America-New_York")).read_time_zone();

    assert_is_new_york(&offsets);
}

#[test]
fn a_tz_variable_naming_a_zone_reads_it_from_the_zone_folder_over_the_local_time_file() {
    let local_time_file = host_shared_zone_files().join("America-New_York");

    assert_eq!(
        time_zone_files(Some("Asia-Tokyo"), local_time_file.clone()).read_time_zone(),
        japan()
    );
    assert_eq!(
        time_zone_files(Some(":Asia-Tokyo"), local_time_file).read_time_zone(),
        japan()
    );
}

#[test]
fn a_tz_variable_naming_a_file_by_its_whole_path_reads_that_file() {
    let tokyo = host_shared_zone_files().join("Asia-Tokyo");

    let whole_path = tokyo.to_str().unwrap();

    assert_eq!(
        time_zone_files(Some(whole_path), PathBuf::from("/nowhere")).read_time_zone(),
        japan()
    );
    assert_eq!(
        time_zone_files(Some(&format!(":{whole_path}")), PathBuf::from("/nowhere"))
            .read_time_zone(),
        japan()
    );
}

fn zone_folder_holding_asia_tokyo(test: &str) -> PathBuf {
    let folder = empty_folder("time-zone", test);
    fs::create_dir_all(folder.join("Asia")).unwrap();
    fs::copy(
        host_shared_zone_files().join("Asia-Tokyo"),
        folder.join("Asia/Tokyo"),
    )
    .unwrap();
    folder
}

#[test]
fn a_zone_name_is_read_in_the_folder_tzdir_names() {
    let folder = zone_folder_holding_asia_tokyo("tzdir");

    let platform_files = TimeZoneFiles::from_variables(
        Some(OsString::from("Asia/Tokyo")),
        Some(folder.into_os_string()),
    );

    assert_eq!(platform_files.read_time_zone(), japan());
}

#[test]
fn with_no_tzdir_or_an_empty_one_zone_names_are_read_in_the_platform_s_zone_folder() {
    let platform_zone_folder = PathBuf::from("/usr/share/zoneinfo");

    assert_eq!(
        TimeZoneFiles::from_variables(None, None).zone_folder,
        platform_zone_folder
    );
    assert_eq!(
        TimeZoneFiles::from_variables(None, Some(OsString::new())).zone_folder,
        platform_zone_folder
    );
    assert_eq!(
        TimeZoneFiles::from_variables(None, None).local_time_file,
        PathBuf::from("/etc/localtime")
    );
}

#[test]
fn a_zone_that_does_not_read_is_utc() {
    let folder = empty_folder("time-zone", "does-not-read");
    let not_a_zone_file = folder.join("not-a-zone-file");
    fs::write(&not_a_zone_file, b"Europe/Paris\n").unwrap();

    assert_eq!(
        time_zone_files(None, folder.join("missing")).read_time_zone(),
        TimeZoneOffsets::utc()
    );
    assert_eq!(
        time_zone_files(None, not_a_zone_file.clone()).read_time_zone(),
        TimeZoneOffsets::utc()
    );
    assert_eq!(
        time_zone_files(Some("No-Such_Zone"), not_a_zone_file).read_time_zone(),
        TimeZoneOffsets::utc()
    );
    assert_eq!(
        time_zone_files(Some(""), host_shared_zone_files().join("America-New_York"))
            .read_time_zone(),
        TimeZoneOffsets::utc()
    );
}

fn host_in_new_york(test: &str) -> (WindowHost<RecordingApp>, PathBuf) {
    let folder = empty_folder("time-zone", test);
    let local_time_file = folder.join("localtime");
    fs::copy(
        host_shared_zone_files().join("America-New_York"),
        &local_time_file,
    )
    .unwrap();
    let mut host = WindowHost::new(RecordingApp::responding(|_| Vec::new()), SURFACE, AT_START);
    host.read_time_zone_from(time_zone_files(None, local_time_file.clone()), AT_START);
    (host, local_time_file)
}

fn sent_time_zones(host: &WindowHost<RecordingApp>) -> Vec<TimeZoneOffsets> {
    host.app()
        .event_kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            HostEventKind::StateChanged(state) => Some(state.preferences.time_zone),
            _ => None,
        })
        .collect()
}

#[test]
fn the_host_sends_the_zone_it_reads_once_told_where_to_read_it() {
    let (host, _) = host_in_new_york("sends-the-zone");

    let sent = sent_time_zones(&host);
    assert_eq!(sent.len(), 1);
    assert_is_new_york(&sent[0]);
    assert_is_new_york(&host.state().preferences.time_zone);
}

#[test]
fn a_zone_changed_while_the_app_runs_is_sent_again_when_the_window_gains_the_focus() {
    let (mut host, local_time_file) = host_in_new_york("changed-zone");
    fs::copy(
        host_shared_zone_files().join("Asia-Tokyo"),
        &local_time_file,
    )
    .unwrap();

    host.set_focus(false, LATER);
    assert_eq!(sent_time_zones(&host).len(), 1);
    host.set_focus(true, LATER);

    assert_eq!(sent_time_zones(&host).last(), Some(&japan()));
    assert_eq!(
        host.app().event_kinds().last(),
        Some(&HostEventKind::WindowFocus(true))
    );
}

#[test]
fn a_zone_that_did_not_change_is_not_sent_again() {
    let (mut host, _) = host_in_new_york("same-zone");

    host.set_focus(true, LATER);

    assert_eq!(sent_time_zones(&host).len(), 1);
}

#[test]
fn a_new_appearance_keeps_the_zone() {
    let (mut host, _) = host_in_new_york("appearance-keeps-zone");

    host.set_appearance(Appearance::Dark, LATER);

    let sent = sent_time_zones(&host);
    assert_eq!(sent.len(), 2);
    assert_is_new_york(&sent[1]);
}
