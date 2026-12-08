use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::TimedPart;

struct Recorder {
    parts: Vec<TimedPart>,
    running_parts: Vec<(usize, StepsInside)>,
}

fn monotonic_clock() -> Duration {
    static FIRST_READ: OnceLock<Instant> = OnceLock::new();
    FIRST_READ.get_or_init(Instant::now).elapsed()
}

thread_local! {
    static PART_TIMING_CLOCK: Cell<fn() -> Duration> = const { Cell::new(monotonic_clock) };
    static RECORDER: RefCell<Recorder> = const {
        RefCell::new(Recorder { parts: Vec::new(), running_parts: Vec::new() })
    };
}

/// Runs `part`, recording how long it took under `name`, inside the part running when it started, if any.
///
/// A part that panics is recorded with the time until the panic. A part whose clock panics as it starts is not
/// recorded, and one whose clock panics as it ends is recorded with a time of zero. A clock that panics as an inner
/// part ends and again as the outer part ends panics while unwinding, which aborts the process; only a test's clock
/// panics.
pub fn time_part<R>(name: &'static str, part: impl FnOnce() -> R) -> R {
    time_running_part(name, StepsInside::Untimed, part)
}

/// Runs `part` as [`time_part`] does, and also times each step run inside it through [`time_step`], with the steps
/// run inside each step.
pub fn time_part_and_its_steps<R>(name: &'static str, part: impl FnOnce() -> R) -> R {
    time_running_part(name, StepsInside::Timed, part)
}

/// Runs `step`, timed as a part under `name` only inside a part that times its steps.
///
/// It is timed when the part running is one that times its steps, or another step, so that the steps inside it are
/// timed too. Anywhere else it runs `step` and reads no clock.
pub fn time_step<R>(name: &'static str, step: impl FnOnce() -> R) -> R {
    let steps_timed = RECORDER.with_borrow(|recorder| {
        recorder
            .running_parts
            .last()
            .is_some_and(|&(_, steps_inside)| steps_inside == StepsInside::Timed)
    });
    if !steps_timed {
        return step();
    }
    time_running_part(name, StepsInside::Timed, step)
}

fn time_running_part<R>(
    name: &'static str,
    steps_inside: StepsInside,
    part: impl FnOnce() -> R,
) -> R {
    let running_part = RunningPart::start(name, steps_inside);
    let result = part();
    drop(running_part);
    result
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepsInside {
    Timed,
    Untimed,
}

struct RunningPart {
    started: Duration,
}

impl RunningPart {
    fn start(name: &'static str, steps_inside: StepsInside) -> Self {
        let started = PART_TIMING_CLOCK.get()();
        RECORDER.with_borrow_mut(|recorder| {
            let inside = recorder
                .running_parts
                .last()
                .and_then(|&(outer_index, _)| recorder.parts.get(outer_index))
                .map(|outer_part| outer_part.name);
            recorder
                .running_parts
                .push((recorder.parts.len(), steps_inside));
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
        let ended_index = RECORDER
            .with_borrow_mut(|recorder| recorder.running_parts.pop().map(|(index, _)| index));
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
            .running_parts
            .first()
            .map_or(recorder.parts.len(), |&(index, _)| index);
        for (running_index, _) in &mut recorder.running_parts {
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

thread_local! {
    static PART_TIMING_CLOCK_READS: Cell<u64> = const { Cell::new(0) };
}

/// A part timing clock for tests, to give [`set_part_timing_clock`].
///
/// Each read on a thread moves it on a millisecond, so a part with no part timed inside it takes 1 ms, and a part
/// takes 1 ms more for each read inside it.
#[must_use]
pub fn part_timing_clock_counting_reads() -> Duration {
    let reads = PART_TIMING_CLOCK_READS.get() + 1;
    PART_TIMING_CLOCK_READS.set(reads);
    Duration::from_millis(reads)
}
