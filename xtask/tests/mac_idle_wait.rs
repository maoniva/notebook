use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use crate::scratch::test_folder;

const TEN_MINUTES_AND_A_SECOND: &str = "\"HIDIdleTime\" = 601000000000";
const NINE_MINUTES: &str = "\"HIDIdleTime\" = 540000000000";

struct Waited {
    may_take_the_keyboard: bool,
    readings_taken: usize,
}

fn waits_at_most_a_minute(name: &str, readings: &[&str]) -> Waited {
    let folder = test_folder(name);
    let programs = folder.join("programs");
    fs::create_dir_all(&programs).expect("a folder");
    fs::write(folder.join("readings"), readings.join("\n") + "\n").expect("the readings");
    for (program, script) in [
        (
            "ioreg",
            "echo taken >>taken\nsed -n \"$(wc -l <taken)p\" readings\n",
        ),
        ("sleep", "exit 0\n"),
    ] {
        let path = programs.join(program);
        fs::write(&path, format!("#!/bin/sh\n{script}")).expect("a program");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("a program");
    }
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/mac-agent-display.sh");
    let status = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "set -eu\n. '{}'\nwait_until_the_mac_is_unused 1",
            tool.display()
        ))
        .current_dir(&folder)
        .env(
            "PATH",
            format!(
                "{}:{}",
                programs.display(),
                std::env::var("PATH").expect("a PATH")
            ),
        )
        .status()
        .expect("sh runs");
    let taken = fs::read_to_string(folder.join("taken")).unwrap_or_default();
    Waited {
        may_take_the_keyboard: status.success(),
        readings_taken: taken.lines().count(),
    }
}

#[test]
fn a_step_that_takes_the_keyboard_starts_once_nobody_used_the_mac_for_ten_minutes() {
    let waited = waits_at_most_a_minute(
        "mac_idle_at_last",
        &[NINE_MINUTES, TEN_MINUTES_AND_A_SECOND],
    );

    assert!(waited.may_take_the_keyboard);
    assert_eq!(waited.readings_taken, 2);
}

#[test]
fn a_step_that_takes_the_keyboard_is_left_out_when_the_wait_runs_out() {
    let waited = waits_at_most_a_minute("mac_in_use", &[NINE_MINUTES; 10]);

    assert!(!waited.may_take_the_keyboard);
    assert_eq!(waited.readings_taken, 3);
}

#[test]
fn a_mac_whose_last_input_cannot_be_read_counts_as_in_use() {
    let waited = waits_at_most_a_minute("mac_idle_unread", &["", "", "", ""]);

    assert!(!waited.may_take_the_keyboard);
}
