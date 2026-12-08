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

/// Runs `part`, recording how long it took under `name`, inside the part running when it started, if any. A part
/// that panics is recorded with the time until the panic.
pub fn time_part<R>(name: &'static str, part: impl FnOnce() -> R) -> R {
    let running = RunningPart::start(name);
    let result = part();
    drop(running);
    result
}

struct RunningPart {
    started: Duration,
}

impl RunningPart {
    fn start(name: &'static str) -> Self {
        RECORDER.with_borrow_mut(|recorder| {
            let inside = recorder
                .running
                .last()
                .and_then(|&running| recorder.parts.get(running))
                .map(|running| running.name);
            recorder.running.push(recorder.parts.len());
            recorder.parts.push(TimedPart {
                name,
                inside,
                took: Duration::ZERO,
            });
        });
        Self {
            started: PART_TIMING_CLOCK.get()(),
        }
    }
}

impl Drop for RunningPart {
    fn drop(&mut self) {
        let took = PART_TIMING_CLOCK.get()().saturating_sub(self.started);
        RECORDER.with_borrow_mut(|recorder| {
            if let Some(index) = recorder.running.pop()
                && let Some(timed) = recorder.parts.get_mut(index)
            {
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
            .running
            .first()
            .copied()
            .unwrap_or(recorder.parts.len());
        for running in &mut recorder.running {
            *running -= ended;
        }
        recorder.parts.drain(..ended).collect()
    })
}

/// Sets the clock this thread's part timing reads, as time since any fixed moment, in place of the monotonic clock,
/// so a test of the parts runs with a fixed clock.
pub fn set_part_timing_clock(clock: fn() -> Duration) {
    PART_TIMING_CLOCK.set(clock);
}
