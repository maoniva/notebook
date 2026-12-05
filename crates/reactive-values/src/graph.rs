use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::arena::ArenaValue;
use crate::set_up;

const FIRST_REVISION: u64 = 1;

/// How long a derived value may run in a debug build. It is to be set from a measurement of the debug build (#334).
const TIME_LIMIT: Duration = Duration::from_millis(4);

struct DerivedRun {
    name: &'static str,
    reads: Vec<Rc<dyn ArenaValue>>,
}

struct Graph {
    revision: Cell<u64>,
    running: RefCell<Vec<DerivedRun>>,
}

thread_local! {
    static GRAPH: Graph = const { Graph { revision: Cell::new(FIRST_REVISION), running: RefCell::new(Vec::new()) } };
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
    let _thread_ending = GRAPH.try_with(|graph| graph.revision.set(graph.revision.get() + 1));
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
}

struct RunningStackPopped;

impl Drop for RunningStackPopped {
    fn drop(&mut self) {
        let _thread_ending = GRAPH.try_with(|graph| graph.running.borrow_mut().pop());
    }
}

/// Runs `compute` as the derived value `name`, recording what it reads. Values cannot be made while it runs. A panic
/// out of it ends the run. In a debug build, a run longer than the time limit panics naming the value.
pub fn run_recording<T>(name: &'static str, compute: impl FnOnce() -> T) -> (T, Sources) {
    GRAPH.with(|graph| {
        graph.running.borrow_mut().push(DerivedRun {
            name,
            reads: Vec::new(),
        });
    });
    let ended = RunningStackPopped;
    let started = cfg!(debug_assertions).then(Instant::now);
    let value = set_up::outside_set_up(compute);
    if let Some(started) = started {
        refuse_run_past_time_limit(name, started.elapsed());
    }
    let reads = GRAPH.with(|graph| {
        graph
            .running
            .borrow_mut()
            .last_mut()
            .map(|run| std::mem::take(&mut run.reads))
    });
    drop(ended);
    (value, Sources(reads.unwrap_or_default()))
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

fn refuse_run_past_time_limit(name: &str, ran_for: Duration) {
    assert!(
        ran_for <= TIME_LIMIT,
        "the derived value `{name}` ran longer than the time limit of {} ms: move its work into a worker value",
        TIME_LIMIT.as_millis()
    );
}
