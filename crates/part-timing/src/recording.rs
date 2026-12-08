use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::TimedPart;

struct Recorder {
    parts: Vec<TimedPart>,
    running_part_indexes: Vec<usize>,
}

fn monotonic_clock() -> Duration {
    static FIRST_READ: OnceLock<Instant> = OnceLock::new();
    FIRST_READ.get_or_init(Instant::now).elapsed()
}

thread_local! {
    static PART_TIMING_CLOCK: Cell<fn() -> Duration> = const { Cell::new(monotonic_clock) };
    static RECORDER: RefCell<Recorder> = const { RefCell::new(Recorder { parts: Vec::new(), running_part_indexes: Vec::new() }) };
}

/// Runs `part`, recording how long it took under `name`, inside the part running when it started, if any. A part
/// that panics is recorded with the time until the panic.
pub fn time_part<R>(name: &'static str, part: impl FnOnce() -> R) -> R {
    let running_part = RunningPart::start(name);
    let result = part();
    drop(running_part);
    result
}

struct RunningPart {
    started: Duration,
}

impl RunningPart {
    fn start(name: &'static str) -> Self {
        let started = PART_TIMING_CLOCK.get()();
        RECORDER.with_borrow_mut(|recorder| {
            let inside = recorder
                .running_part_indexes
                .last()
                .and_then(|&outer_index| recorder.parts.get(outer_index))
                .map(|outer_part| outer_part.name);
            recorder.running_part_indexes.push(recorder.parts.len());
            recorder.parts.push(TimedPart {
                name,
                inside,
                took: Duration::ZERO,
            });
        });
        Self { started }
    }
}

impl Drop for RunningPart {
    fn drop(&mut self) {
        let ended_index = RECORDER.with_borrow_mut(|recorder| recorder.running_part_indexes.pop());
        let took = PART_TIMING_CLOCK.get()().saturating_sub(self.started);
        RECORDER.with_borrow_mut(|recorder| {
            if let Some(timed) = ended_index.and_then(|index| recorder.parts.get_mut(index)) {
                timed.took = took;
            }
        });
    }
}

/// The parts this thread timed that ended since the last call, in the order they started. A part still running, and
/// every part that started after it, stays to be taken by a later call.
#[must_use]
pub fn take_timed_parts() -> Vec<TimedPart> {
    RECORDER.with_borrow_mut(|recorder| {
        let ended = recorder
            .running_part_indexes
            .first()
            .copied()
            .unwrap_or(recorder.parts.len());
        for running_index in &mut recorder.running_part_indexes {
            *running_index -= ended;
        }
        recorder.parts.drain(..ended).collect()
    })
}

/// Sets the clock this thread's part timing reads, as time since any fixed moment, in place of the monotonic clock,
/// so a test of the parts runs with a fixed clock.
///
/// Only tests call it: a test cannot see a part's time otherwise.
pub fn set_part_timing_clock(clock: fn() -> Duration) {
    PART_TIMING_CLOCK.set(clock);
}
