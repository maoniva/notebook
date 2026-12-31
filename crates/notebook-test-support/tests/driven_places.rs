use geometry::Size;
use host_contract::{Haptics, HostAbilities};
use host_test::linux_desktop_state;
use notebook_test_support::{DrivenPlace, driven_place_of_script_file};

use crate::support::new_test_folder;

fn place_on_linux(text: &str) -> Result<DrivenPlace, (usize, String)> {
    place(text, linux_desktop_state(Size::new(480.0, 720.0)).abilities)
}

fn place(text: &str, abilities: HostAbilities) -> Result<DrivenPlace, (usize, String)> {
    let folder = new_test_folder();
    let script = folder.path().join("placed.script");
    std::fs::write(&script, text).expect("the script is written");
    driven_place_of_script_file(&script, abilities)
        .map_err(|failure| (failure.line, failure.message))
}

fn script(scene: &str, step: &str) -> String {
    format!(
        "note\n  body \"Groceries\"\n{scene}\napp area 480 by 720\nlaunched at 2026-01-01 12:00:00\n\n{step}\n"
    )
}

#[test]
fn a_script_of_the_windows_own_abilities_is_driven() {
    assert_eq!(
        place_on_linux(&script("host linux desktop", "refresh")),
        Ok(DrivenPlace::DrivenWindow)
    );
}

#[test]
fn a_script_of_two_hosts_is_driven_when_the_window_is_one_of_them() {
    assert_eq!(
        place_on_linux(&script("host macos desktop, linux desktop", "refresh")),
        Ok(DrivenPlace::DrivenWindow)
    );
}

#[test]
fn a_script_of_another_platforms_abilities_is_not_driven() {
    assert_eq!(
        place_on_linux(&script("host macos desktop", "refresh")),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_with_reduced_motion_is_not_driven() {
    assert_eq!(
        place_on_linux(&script("reduced motion\nhost linux desktop", "refresh")),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_whose_scene_names_a_time_zone_is_not_driven() {
    assert_eq!(
        place_on_linux(&script(
            "time zone Asia/Tokyo\nhost linux desktop",
            "refresh"
        )),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_whose_scene_names_a_gesture_value_is_not_driven() {
    assert_eq!(
        place_on_linux(&script(
            "gesture value mouse drag distance 6\nhost linux desktop",
            "refresh"
        )),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_that_changes_the_time_zone_is_not_driven() {
    assert_eq!(
        place_on_linux(&script(
            "host linux desktop",
            "refresh\ntime zone Asia/Tokyo"
        )),
        Ok(DrivenPlace::SceneDoesNotSay(
            "the script's step \"time zone Asia/Tokyo\" is one only the test host can take"
                .to_owned()
        ))
    );
}

#[test]
fn a_script_with_a_step_only_the_test_host_takes_is_not_driven() {
    assert_eq!(
        place_on_linux(&script(
            "host linux desktop",
            "platform starts dragging the selection"
        )),
        Ok(DrivenPlace::SceneDoesNotSay(
            "the script's step \"platform starts dragging the selection\" is one only the test host can take"
                .to_owned()
        ))
    );
}

#[test]
fn a_script_with_such_a_step_says_so_by_keeping_to_the_test_host() {
    assert_eq!(
        place_on_linux(&script(
            "test host only\nhost linux desktop",
            "platform starts dragging the selection"
        )),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_of_another_platform_with_such_a_step_needs_no_more_said() {
    assert_eq!(
        place_on_linux(&script(
            "host macos desktop",
            "platform starts dragging the selection"
        )),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_window_with_abilities_no_script_names_runs_none_and_no_scene_says_why() {
    let mut abilities = linux_desktop_state(Size::new(480.0, 720.0)).abilities;
    abilities.haptics = Haptics::Played;

    assert_eq!(
        place(&script("host linux desktop", "refresh"), abilities),
        Ok(DrivenPlace::SceneDoesNotSay(
            "the script runs under the host abilities of linux desktop, which this host does not have".to_owned()
        ))
    );
}

#[test]
fn a_script_kept_on_the_test_host_is_not_driven() {
    assert_eq!(
        place_on_linux(&script("test host only\nhost linux desktop", "refresh")),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_page_of_controls_is_not_driven() {
    assert_eq!(
        place_on_linux("controls menu\nhost linux desktop\napp area 400 by 300\n\nrefresh\n"),
        Ok(DrivenPlace::NotThisWindow)
    );
}

#[test]
fn a_script_of_several_devices_is_told_apart() {
    assert_eq!(
        place_on_linux(&script("devices A B\nhost linux desktop", "on A: refresh")),
        Ok(DrivenPlace::SeveralDevices)
    );
}

#[test]
fn a_line_that_cannot_be_read_is_named() {
    let failed = place_on_linux(&script("host linux desktop", "dance"));

    assert_eq!(failed.map_err(|(line, _)| line), Err(7));
}
