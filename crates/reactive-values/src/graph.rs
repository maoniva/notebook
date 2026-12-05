use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;

use crate::arena::Node;
use crate::set_up;

const FIRST_REVISION: u64 = 1;

struct DerivedRun {
    name: &'static str,
    reads: Vec<Rc<dyn Node>>,
}

struct Graph {
    revision: Cell<u64>,
    runs: RefCell<Vec<DerivedRun>>,
}

thread_local! {
    static GRAPH: Graph = const { Graph { revision: Cell::new(FIRST_REVISION), runs: RefCell::new(Vec::new()) } };
}

/// The thread's revision: it starts at 1 and each write that changes a value raises it by one.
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

pub fn record_read(source: &Rc<dyn Node>) {
    GRAPH.with(|graph| {
        if let Some(run) = graph.runs.borrow_mut().last_mut()
            && !run.reads.iter().any(|read| Rc::ptr_eq(read, source))
        {
            run.reads.push(Rc::clone(source));
        }
    });
}

/// The values a run read, kept by a derived value to tell whether it must run again.
#[derive(Default)]
pub struct Sources(Vec<Rc<dyn Node>>);

impl Sources {
    pub fn changed_since(&self, revision: u64) -> bool {
        self.0.iter().any(|source| source.changed_at() > revision)
    }
}

/// Runs `compute` as the derived value `name`, recording what it reads. Values cannot be made while it runs.
pub fn run_recording<T>(name: &'static str, compute: impl FnOnce() -> T) -> (T, Sources) {
    GRAPH.with(|graph| {
        graph.runs.borrow_mut().push(DerivedRun {
            name,
            reads: Vec::new(),
        });
    });
    let value = set_up::outside_set_up(compute);
    let run = GRAPH.with(|graph| graph.runs.borrow_mut().pop());
    (value, Sources(run.map(|run| run.reads).unwrap_or_default()))
}

/// Panics in a debug build when a derived value is running: a derived value has no effects.
pub fn refuse_write_while_running(value_name: &str, written_at: &Location<'static>) {
    if !cfg!(debug_assertions) {
        return;
    }
    let running = GRAPH.with(|graph| graph.runs.borrow().last().map(|run| run.name));
    if let Some(running) = running {
        panic!(
            "the value `{value_name}` was written at {} while the derived value `{running}` ran: a derived value has no effects",
            set_up::file_and_line(written_at)
        );
    }
}
