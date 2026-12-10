use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;
use std::time::Duration;

use crate::arena::ArenaValue;
use crate::set_up;

const FIRST_REVISION: u64 = 1;

const DERIVED_RUN_TIME_LIMIT: Duration = Duration::from_millis(4);

struct DerivedRun {
    name: &'static str,
    reads: Vec<Rc<dyn ArenaValue>>,
    time_in_inner_runs: Duration,
}

struct Graph {
    revision: Cell<u64>,
    last_drop_stamp: Cell<u64>,
    running: RefCell<Vec<DerivedRun>>,
}

thread_local! {
    static TIME_LIMIT_CLOCK: Cell<Option<fn() -> Duration>> = const { Cell::new(None) };
}

/// Sets the clock this thread's time limit reads, as time since any fixed moment, so a test runs with a clock of its
/// own.
///
/// Until a clock is set or offered, the thread times nothing.
pub fn set_time_limit_clock(clock: fn() -> Duration) {
    TIME_LIMIT_CLOCK.set(Some(clock));
}

/// Sets the clock this thread's time limit reads unless one is set already.
///
/// A host offers the time its interface thread itself has worked as it starts, and a clock a test set before stays.
pub fn offer_time_limit_clock(clock: fn() -> Duration) {
    if TIME_LIMIT_CLOCK.get().is_none() {
        set_time_limit_clock(clock);
    }
}

fn read_time_limit_clock() -> Option<Duration> {
    TIME_LIMIT_CLOCK.get().map(|clock| clock())
}

thread_local! {
    static GRAPH: Graph = const { Graph { revision: Cell::new(FIRST_REVISION), last_drop_stamp: Cell::new(0), running: RefCell::new(Vec::new()) } };
}

/// The thread's revision: it starts at 1, and each write that changes a value and each drop of a scope that held values
/// raises it by one.
#[must_use]
pub fn revision() -> u64 {
    GRAPH.with(|graph| graph.revision.get())
}

pub fn next_stamp() -> u64 {
    GRAPH.with(|graph| {
        let stamp = graph.revision.get() + 1;
        graph.revision.set(stamp);
        stamp
    })
}

/// Raises the revision when values were dropped, so that a derived value that read one is brought up to date, runs
/// again and reads it. Does nothing while the thread ends.
pub fn stamp_dropped_values() {
    let _thread_ending = GRAPH.try_with(|graph| {
        let stamp = graph.revision.get() + 1;
        graph.revision.set(stamp);
        graph.last_drop_stamp.set(stamp);
    });
}

/// The revision of the thread's last drop of a scope that held values, or 0 before any.
pub fn last_drop_stamp() -> u64 {
    GRAPH.with(|graph| graph.last_drop_stamp.get())
}

pub fn record_read(source: &Rc<dyn ArenaValue>) {
    GRAPH.with(|graph| {
        if let Some(run) = graph.running.borrow_mut().last_mut()
            && !run.reads.iter().any(|read| Rc::ptr_eq(read, source))
        {
            run.reads.push(Rc::clone(source));
        }
    });
}

/// The values a run read, kept by a derived value to tell whether it must run again.
#[derive(Default)]
pub struct Sources(Vec<Rc<dyn ArenaValue>>);

impl Sources {
    pub fn changed_since(&self, revision: u64) -> bool {
        self.0.iter().any(|source| source.changed_at() > revision)
    }

    pub fn gather_written_reads(&self, gathered: &mut Vec<Rc<dyn ArenaValue>>) {
        for source in &self.0 {
            Rc::clone(source).gather_written_reads(gathered);
        }
    }

    pub fn newest_stamp(&self) -> u64 {
        self.0
            .iter()
            .map(|source| source.changed_at())
            .max()
            .unwrap_or(0)
    }
}

struct RunningStackPopped;

impl Drop for RunningStackPopped {
    fn drop(&mut self) {
        let _thread_ending = GRAPH.try_with(|graph| graph.running.borrow_mut().pop());
    }
}

/// Runs `compute` as the derived value `name`, recording what it reads. Values cannot be made while it runs. A panic
/// out of it ends the run. In a debug build, a run whose own time, without the runs inside it, is longer than the
/// time limit panics naming the value.
pub fn run_recording<T>(name: &'static str, compute: impl FnOnce() -> T) -> (T, Sources) {
    run_recording_held_to_time_limit(name, compute, cfg!(debug_assertions))
}

/// Runs `compute` again as [`run_recording`] does, for the check switch, which no time limit holds.
pub fn run_again_for_check<T>(name: &'static str, compute: impl FnOnce() -> T) -> (T, Sources) {
    run_recording_held_to_time_limit(name, compute, false)
}

fn run_recording_held_to_time_limit<T>(
    name: &'static str,
    compute: impl FnOnce() -> T,
    held_to_time_limit: bool,
) -> (T, Sources) {
    GRAPH.with(|graph| {
        graph.running.borrow_mut().push(DerivedRun {
            name,
            reads: Vec::new(),
            time_in_inner_runs: Duration::ZERO,
        });
    });
    let ended = RunningStackPopped;
    let started = held_to_time_limit.then(read_time_limit_clock).flatten();
    let value = set_up::outside_set_up(compute);
    let (reads, time_in_inner_runs) = GRAPH.with(|graph| {
        graph
            .running
            .borrow_mut()
            .last_mut()
            .map(|run| (std::mem::take(&mut run.reads), run.time_in_inner_runs))
            .unwrap_or_default()
    });
    drop(ended);
    if let Some(started) = started {
        let ran_for = count_as_inner_run_of_the_running_value(started);
        refuse_run_past_time_limit(name, ran_for.saturating_sub(time_in_inner_runs));
    }
    (value, Sources(reads))
}

fn count_as_inner_run_of_the_running_value(started: Duration) -> Duration {
    let ran_for = read_time_limit_clock().map_or(Duration::ZERO, |now| now.saturating_sub(started));
    GRAPH.with(|graph| {
        if let Some(outer) = graph.running.borrow_mut().last_mut() {
            outer.time_in_inner_runs += ran_for;
        }
    });
    ran_for
}

struct RunningStackPutBack {
    outer: Vec<DerivedRun>,
}

impl Drop for RunningStackPutBack {
    fn drop(&mut self) {
        let outer = std::mem::take(&mut self.outer);
        let _thread_ending = GRAPH.try_with(|graph| *graph.running.borrow_mut() = outer);
    }
}

/// Runs `run` as though no derived value ran: what it reads is no source of one, and its time is no part of one's
/// own time.
pub fn run_outside_derived_values<R>(run: impl FnOnce() -> R) -> R {
    let started = cfg!(debug_assertions).then(read_time_limit_clock).flatten();
    let put_back = RunningStackPutBack {
        outer: GRAPH.with(|graph| graph.running.take()),
    };
    let value = run();
    drop(put_back);
    if let Some(started) = started {
        count_as_inner_run_of_the_running_value(started);
    }
    value
}

/// The name of the derived value running now, if any.
pub fn running_derived_value() -> Option<&'static str> {
    GRAPH.with(|graph| graph.running.borrow().last().map(|run| run.name))
}

/// Panics in a debug build when a derived value is running: a derived value has no effects.
pub fn refuse_write_while_running(value_name: &str, written_at: &Location<'static>) {
    if !cfg!(debug_assertions) {
        return;
    }
    if let Some(running) = running_derived_value() {
        panic!(
            "the value `{value_name}` was written at {} while the derived value `{running}` ran: a derived value has no effects",
            set_up::file_and_line(written_at)
        );
    }
}

fn refuse_run_past_time_limit(name: &str, own_time: Duration) {
    assert!(
        own_time <= DERIVED_RUN_TIME_LIMIT,
        "the value `{name}` was worked out for longer than the time limit of {} ms: move the work into a worker value",
        DERIVED_RUN_TIME_LIMIT.as_millis()
    );
}
