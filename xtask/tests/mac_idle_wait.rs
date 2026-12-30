use std::fs;
use std::path::Path;
use std::process::Command;

use crate::scratch::{path_with_programs_first, test_folder, write_program};

const TEN_MINUTES_AND_A_SECOND: &str = "\"HIDIdleTime\" = 601000000000";
const NINE_MINUTES: &str = "\"HIDIdleTime\" = 540000000000";

struct Waited {
    may_take_the_keyboard: bool,
    readings_taken: usize,
    seconds_slept: u32,
    errors: String,
}

fn wait_for_an_unused_mac(name: &str, minutes: &str, readings: &[&str]) -> Waited {
    let folder = test_folder(name);
    let _gone = fs::remove_dir_all(&folder);
    let programs = folder.join("programs");
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("readings"), readings.join("\n") + "\n").expect("the readings");
    write_program(
        &programs.join("ioreg"),
        "echo taken >>taken\nsed -n \"$(wc -l <taken)p\" readings\n",
    );
    write_program(&programs.join("sleep"), "echo \"$1\" >>slept\n");
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/mac-agent-display.sh");
    let output = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "set -eu\n. '{}'\nwait_until_the_mac_is_unused {minutes}",
            tool.display()
        ))
        .current_dir(&folder)
        .env("PATH", path_with_programs_first(&programs))
        .output()
        .expect("sh runs");
    let taken = fs::read_to_string(folder.join("taken")).unwrap_or_default();
    let slept = fs::read_to_string(folder.join("slept")).unwrap_or_default();
    Waited {
        may_take_the_keyboard: output.status.success(),
        readings_taken: taken.lines().count(),
        seconds_slept: slept
            .lines()
            .map(|seconds| seconds.parse::<u32>().expect("a number of seconds"))
            .sum(),
        errors: String::from_utf8(output.stderr).expect("UTF-8"),
    }
}

#[test]
fn a_step_that_takes_the_keyboard_starts_once_nobody_used_the_mac_for_ten_minutes() {
    let waited = wait_for_an_unused_mac(
        "mac_idle_at_last",
        "1",
        &[NINE_MINUTES, TEN_MINUTES_AND_A_SECOND],
    );

    assert!(waited.may_take_the_keyboard);
    assert_eq!(waited.readings_taken, 2);
    assert_eq!(waited.errors, "");
}

#[test]
fn a_step_that_takes_the_keyboard_is_left_out_when_the_wait_runs_out() {
    let waited = wait_for_an_unused_mac("mac_in_use", "1", &[NINE_MINUTES; 10]);

    assert!(!waited.may_take_the_keyboard);
    assert_eq!(waited.seconds_slept, 60);
    assert_eq!(
        waited.errors,
        "the Mac is in use: leave out the step that takes the keyboard, and say it was not tried\n"
    );
}

#[test]
fn the_wait_for_an_unused_mac_lasts_half_an_hour_unless_told() {
    let waited = wait_for_an_unused_mac("mac_in_use_for_long", "", &[NINE_MINUTES; 100]);

    assert!(!waited.may_take_the_keyboard);
    assert_eq!(waited.seconds_slept, 1800);
}

#[test]
fn a_mac_whose_last_input_cannot_be_read_counts_as_in_use() {
    let waited = wait_for_an_unused_mac("mac_idle_unread", "1", &["", "", "", ""]);

    assert!(!waited.may_take_the_keyboard);
}
