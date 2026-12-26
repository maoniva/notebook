#![cfg(target_os = "linux")]

use std::io::{Result, Write};

use notebook_test_support::{Recipe, make_generated_library, time_layout_settings};

use crate::support::new_test_folder;

const MOVES_THAT_MAY_WAIT_FOR_A_LOCK_OR_A_REPLY: usize = 5;

#[derive(Default)]
struct ProcessorYieldsAtEachDragLine(Vec<u32>);

impl Write for ProcessorYieldsAtEachDragLine {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        if buf.starts_with(b"drag over appearance preview") {
            self.0.push(times_this_thread_gave_up_the_processor()?);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

fn times_this_thread_gave_up_the_processor() -> Result<u32> {
    let status = std::fs::read_to_string("/proc/thread-self/status")?;
    let count = status
        .lines()
        .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
        .and_then(|count| count.trim().parse().ok());
    count.ok_or_else(|| {
        std::io::Error::other(
            "the kernel does not count how often this thread gave up the processor",
        )
    })
}

#[test]
fn the_drag_over_the_appearance_preview_keeps_the_processor_busy_between_moves() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let mut yields = ProcessorYieldsAtEachDragLine::default();

    time_layout_settings(path, &mut yields).expect("the changes are timed");

    let ProcessorYieldsAtEachDragLine(yields) = yields;
    assert_eq!(
        yields.len(),
        20,
        "the start of each drag line comes in a write of its own"
    );
    let moves_that_gave_up_the_processor = yields
        .windows(2)
        .filter(|yields| yields[1] > yields[0])
        .count();
    assert!(moves_that_gave_up_the_processor <= MOVES_THAT_MAY_WAIT_FOR_A_LOCK_OR_A_REPLY);
}
