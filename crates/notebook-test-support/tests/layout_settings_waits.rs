#![cfg(target_os = "linux")]

use std::io::{Result, Write};

use notebook_test_support::{Recipe, make_generated_library, time_layout_settings};

use crate::support::new_test_folder;

#[derive(Default)]
struct SleepsAtEachDragLine(Vec<u32>);

impl Write for SleepsAtEachDragLine {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        if bytes.starts_with(b"drag over appearance preview") {
            self.0.push(times_this_thread_slept()?);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

fn times_this_thread_slept() -> Result<u32> {
    let status = std::fs::read_to_string("/proc/thread-self/status")?;
    let count = status
        .lines()
        .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
        .and_then(|count| count.trim().parse().ok());
    count.ok_or_else(|| std::io::Error::other("the kernel counts no sleeps of this thread"))
}

#[test]
fn the_drag_over_the_appearance_preview_keeps_the_processor_busy_between_moves() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let mut sleeps = SleepsAtEachDragLine::default();

    time_layout_settings(path, &mut sleeps).expect("the changes are timed");

    let SleepsAtEachDragLine(sleeps) = sleeps;
    assert_eq!(sleeps.len(), 20);
    let moves_with_a_sleep_after_them = sleeps
        .windows(2)
        .filter(|sleeps| sleeps[1] > sleeps[0])
        .count();
    assert!(moves_with_a_sleep_after_them <= 5);
}
