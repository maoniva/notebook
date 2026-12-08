use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::TimedPart;

struct Recorder {
    parts: Vec<TimedPart>,
    running: Vec<usize>,
}

fn monotonic_clock() -> Duration {
    static FIRST_READ: OnceLock<Instant> = OnceLock::new();
    FIRST_READ.get_or_init(Instant::now).elapsed()
}

thread_local! {
    static PART_TIMING_CLOCK: Cell<fn() -> Duration> = const { Cell::new(monotonic_clock) };
    static RECORDER: RefCell<Recorder> = const { RefCell::new(Recorder { parts: Vec::new(), running: Vec::new() }) };
}

/// Runs `part`, recording how long it took under `name`, inside the part running when it started, if any.
pub fn time_part<R>(name: &'static str, part: impl FnOnce() -> R) -> R {
    let index = RECORDER.with_borrow_mut(|recorder| {
        let inside = recorder
            .running
            .last()
            .and_then(|&running| recorder.parts.get(running))
            .map(|running| running.name);
        recorder.parts.push(TimedPart {
            name,
            inside,
            took: Duration::ZERO,
        });
        let index = recorder.parts.len() - 1;
        recorder.running.push(index);
        index
    });
    let started = PART_TIMING_CLOCK.get()();
    let result = part();
    let took = PART_TIMING_CLOCK.get()().saturating_sub(started);
    RECORDER.with_borrow_mut(|recorder| {
        recorder.running.pop();
        if let Some(timed) = recorder.parts.get_mut(index) {
            timed.took = took;
        }
    });
    result
}

/// The parts this thread timed since the last call, in the order they started. A host takes them between frames,
/// when no part runs.
#[must_use]
pub fn take_timed_parts() -> Vec<TimedPart> {
    RECORDER.with_borrow_mut(|recorder| std::mem::take(&mut recorder.parts))
}

/// Sets the clock this thread's part timing reads, as time since any fixed moment, in place of the monotonic clock,
/// so a test of the parts runs with a fixed clock.
pub fn set_part_timing_clock(clock: fn() -> Duration) {
    PART_TIMING_CLOCK.set(clock);
}
