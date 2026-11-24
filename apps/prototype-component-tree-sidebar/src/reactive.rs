//! PROTOTYPE. A pull-only graph for one thread: reactive values, derived values and worker values (issue 286).
//!
//! A write only stamps. A derived value runs again only when read and only when a source it read last time has a
//! newer stamp; it takes a new stamp only when its result differs. With the check switch on, every derived value
//! read in a frame runs again and must give the value it kept, or the frame panics: a read went untracked.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

trait Source {
    fn changed_at(&self) -> u64;
}

trait Checked {
    fn check_kept(&self) -> Option<&'static str>;
}

#[derive(Default)]
struct Graph {
    revision: Cell<u64>,
    reads_of_running: RefCell<Option<Vec<Rc<dyn Source>>>>,
    running: Cell<u32>,
    checked_values: RefCell<Vec<Weak<dyn Checked>>>,
    check_reads: Cell<bool>,
}

thread_local! {
    static GRAPH: Graph = Graph { revision: Cell::new(1), ..Graph::default() };
}

fn with_graph<R>(f: impl FnOnce(&Graph) -> R) -> R {
    GRAPH.with(f)
}

pub fn revision() -> u64 {
    with_graph(|graph| graph.revision.get())
}

/// Turns on the switch that works out every derived value again when it is checked, and fails on a difference.
pub fn check_reads(on: bool) {
    with_graph(|graph| graph.check_reads.set(on));
}

/// Works out every live derived value again and panics naming the first whose kept value differs.
pub fn check_every_derived_value() {
    if !with_graph(|graph| graph.check_reads.get()) {
        return;
    }
    let values: Vec<_> = with_graph(|graph| {
        graph.checked_values.borrow_mut().retain(|value| value.strong_count() > 0);
        graph.checked_values.borrow().iter().filter_map(Weak::upgrade).collect()
    });
    for value in values {
        if let Some(name) = value.check_kept() {
            panic!("the derived value `{name}` kept a value that differs from working it out again: a read went untracked");
        }
    }
}

fn record_read(source: Rc<dyn Source>) {
    with_graph(|graph| {
        if let Some(reads) = graph.reads_of_running.borrow_mut().as_mut()
            && !reads.iter().any(|read| Rc::ptr_eq(read, &source))
        {
            reads.push(source);
        }
    });
}

fn run_recording<T>(compute: impl FnOnce() -> T) -> (T, Vec<Rc<dyn Source>>) {
    let outer = with_graph(|graph| {
        graph.running.set(graph.running.get() + 1);
        graph.reads_of_running.replace(Some(Vec::new()))
    });
    let value = compute();
    let reads = with_graph(|graph| {
        graph.running.set(graph.running.get() - 1);
        graph.reads_of_running.replace(outer).unwrap_or_default()
    });
    (value, reads)
}

fn run_untracked<T>(compute: impl FnOnce() -> T) -> T {
    let outer = with_graph(|graph| graph.reads_of_running.replace(None));
    let value = compute();
    with_graph(|graph| graph.reads_of_running.replace(outer));
    value
}

struct ReactiveNode<T> {
    value: RefCell<T>,
    changed_at: Cell<u64>,
}

impl<T> Source for ReactiveNode<T> {
    fn changed_at(&self) -> u64 {
        self.changed_at.get()
    }
}

/// A value written by its one writer.
pub struct Reactive<T: 'static> {
    node: Rc<ReactiveNode<T>>,
}

impl<T> Clone for Reactive<T> {
    fn clone(&self) -> Self {
        Self { node: Rc::clone(&self.node) }
    }
}

impl<T: PartialEq + Clone + 'static> Reactive<T> {
    pub fn new(value: T) -> Self {
        Self { node: Rc::new(ReactiveNode { value: RefCell::new(value), changed_at: Cell::new(revision()) }) }
    }

    pub fn get(&self) -> T {
        self.with(Clone::clone)
    }

    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        record_read(Rc::clone(&self.node) as Rc<dyn Source>);
        read(&self.node.value.borrow())
    }

    pub fn get_untracked(&self) -> T {
        self.node.value.borrow().clone()
    }

    /// Writes the value; an equal value changes nothing. A write while a derived value runs panics.
    pub fn set(&self, value: T) {
        assert!(with_graph(|graph| graph.running.get()) == 0, "a reactive value was written while a derived value ran");
        if *self.node.value.borrow() == value {
            return;
        }
        *self.node.value.borrow_mut() = value;
        let stamp = with_graph(|graph| {
            graph.revision.set(graph.revision.get() + 1);
            graph.revision.get()
        });
        self.node.changed_at.set(stamp);
    }
}

struct DerivedNode<T> {
    name: &'static str,
    compute: Box<dyn Fn() -> T>,
    value: RefCell<Option<T>>,
    sources: RefCell<Vec<Rc<dyn Source>>>,
    changed_at: Cell<u64>,
    checked_at: Cell<u64>,
    runs: Cell<u64>,
}

impl<T: PartialEq> Source for DerivedNode<T> {
    fn changed_at(&self) -> u64 {
        let now = revision();
        let checked_at = self.checked_at.get();
        if checked_at == now {
            return self.changed_at.get();
        }
        let stale = self.value.borrow().is_none()
            || self.sources.borrow().iter().any(|source| source.changed_at() > checked_at);
        if stale {
            let (value, sources) = run_recording(|| (self.compute)());
            self.runs.set(self.runs.get() + 1);
            *self.sources.borrow_mut() = sources;
            if self.value.borrow().as_ref() != Some(&value) {
                *self.value.borrow_mut() = Some(value);
                self.changed_at.set(now);
            }
        }
        self.checked_at.set(now);
        self.changed_at.get()
    }
}

impl<T: PartialEq> Checked for DerivedNode<T> {
    fn check_kept(&self) -> Option<&'static str> {
        if self.checked_at.get() != revision() {
            return None;
        }
        let again = run_untracked(|| (self.compute)());
        (self.value.borrow().as_ref() != Some(&again)).then_some(self.name)
    }
}

/// A value worked out from others and kept until one of them changes.
pub struct Derived<T: 'static> {
    node: Rc<DerivedNode<T>>,
}

impl<T> Clone for Derived<T> {
    fn clone(&self) -> Self {
        Self { node: Rc::clone(&self.node) }
    }
}

impl<T: PartialEq + 'static> Derived<T> {
    pub fn new(name: &'static str, compute: impl Fn() -> T + 'static) -> Self {
        let node = Rc::new(DerivedNode {
            name,
            compute: Box::new(compute),
            value: RefCell::new(None),
            sources: RefCell::new(Vec::new()),
            changed_at: Cell::new(0),
            checked_at: Cell::new(0),
            runs: Cell::new(0),
        });
        let checked: Rc<dyn Checked> = Rc::clone(&node) as Rc<dyn Checked>;
        with_graph(|graph| graph.checked_values.borrow_mut().push(Rc::downgrade(&checked)));
        Self { node }
    }

    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        self.node.changed_at();
        record_read(Rc::clone(&self.node) as Rc<dyn Source>);
        let value = self.node.value.borrow();
        read(value.as_ref().expect("brought up to date"))
    }

    /// Brings the value up to date and gives the revision it last changed at.
    pub fn changed_at(&self) -> u64 {
        self.node.changed_at()
    }

    /// How many times it was worked out, for counting what draws again.
    pub fn runs(&self) -> u64 {
        self.node.runs.get()
    }
}

impl<T: PartialEq + Clone + 'static> Derived<T> {
    pub fn get(&self) -> T {
        self.with(Clone::clone)
    }
}

/// A worker value: ready with a value, or pending with the last ready value if there was one.
#[derive(Clone, Debug, PartialEq)]
pub enum WorkerState<T> {
    Ready(T),
    Pending(Option<T>),
}

impl<T> WorkerState<T> {
    pub const fn latest(&self) -> Option<&T> {
        match self {
            Self::Ready(value) | Self::Pending(Some(value)) => Some(value),
            Self::Pending(None) => None,
        }
    }
}

/// What a piece of work is given: its number, a way to tell it was overtaken, and the way back.
pub struct WorkRequest<T> {
    pub number: u64,
    latest: Arc<AtomicU64>,
    arrivals: Sender<Arrival>,
    wake: Arc<dyn Fn() + Send + Sync>,
    worker: u64,
    kind: std::marker::PhantomData<fn(T)>,
}

impl<T: Send + 'static> WorkRequest<T> {
    pub fn overtaken(&self) -> bool {
        self.latest.load(Ordering::Relaxed) != self.number
    }

    pub fn answer(self, value: T) {
        let arrival = Arrival { worker: self.worker, number: self.number, value: Box::new(value) };
        if self.arrivals.send(arrival).is_ok() {
            (self.wake)();
        }
    }
}

struct Arrival {
    worker: u64,
    number: u64,
    value: Box<dyn Any + Send>,
}

trait WorkerSlot {
    fn refresh(&self);
    fn take(&self, number: u64, value: Box<dyn Any + Send>) -> bool;
    fn pending(&self) -> bool;
}

struct WorkerNode<I: 'static, T: 'static> {
    id: u64,
    input: Derived<I>,
    start: Box<dyn Fn(I, WorkRequest<T>)>,
    state: Reactive<WorkerState<T>>,
    requested_at: Cell<u64>,
    latest: Arc<AtomicU64>,
    answered: Cell<u64>,
}

impl<I: PartialEq + Clone, T: PartialEq + Clone + Send> WorkerSlot for WorkerNode<I, T> {
    fn refresh(&self) {
        let changed_at = self.input.changed_at();
        if changed_at <= self.requested_at.get() && self.requested_at.get() != 0 {
            return;
        }
        self.requested_at.set(changed_at.max(1));
        let number = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let last = self.state.get_untracked().latest().cloned();
        self.state.set(WorkerState::Pending(last));
        let (arrivals, wake) = WORKERS.with(|workers| (workers.sender.clone(), Arc::clone(&*workers.wake.lock().unwrap())));
        let input = run_untracked(|| self.input.get());
        let request = WorkRequest { number, latest: Arc::clone(&self.latest), arrivals, wake, worker: self.id, kind: std::marker::PhantomData };
        (self.start)(input, request);
    }

    fn pending(&self) -> bool {
        self.answered.get() != self.latest.load(Ordering::Relaxed)
    }

    fn take(&self, number: u64, value: Box<dyn Any + Send>) -> bool {
        if number != self.latest.load(Ordering::Relaxed) {
            return false;
        }
        let Ok(value) = value.downcast::<T>() else { return false };
        self.answered.set(number);
        self.state.set(WorkerState::Ready(*value));
        true
    }
}

struct Workers {
    sender: Sender<Arrival>,
    receiver: Receiver<Arrival>,
    slots: RefCell<Vec<(u64, Weak<dyn WorkerSlot>)>>,
    wake: Mutex<Arc<dyn Fn() + Send + Sync>>,
    next_id: Cell<u64>,
    dropped: Cell<u64>,
}

thread_local! {
    static WORKERS: Workers = {
        let (sender, receiver) = channel();
        Workers { sender, receiver, slots: RefCell::new(Vec::new()), wake: Mutex::new(Arc::new(|| {})), next_id: Cell::new(1), dropped: Cell::new(0) }
    };
}

/// Gives the host's wake, which every answer calls after it is sent.
pub fn wake_workers_with(wake: impl Fn() + Send + Sync + 'static) {
    WORKERS.with(|workers| *workers.wake.lock().unwrap() = Arc::new(wake));
}

/// Starts the work of every worker value whose inputs changed. Called before a frame, never inside drawing.
pub fn refresh_workers() {
    let slots: Vec<_> = WORKERS.with(|workers| {
        workers.slots.borrow_mut().retain(|(_, slot)| slot.strong_count() > 0);
        workers.slots.borrow().iter().filter_map(|(_, slot)| slot.upgrade()).collect()
    });
    for slot in slots {
        slot.refresh();
    }
}

/// Writes every answer that arrived into its worker value, dropping those whose request is no longer the latest.
/// Gives how many were taken in.
pub fn take_in_answers() -> usize {
    let arrivals: Vec<Arrival> = WORKERS.with(|workers| workers.receiver.try_iter().collect());
    let mut taken = 0;
    for arrival in arrivals {
        let slot = WORKERS.with(|workers| {
            workers.slots.borrow().iter().find(|(id, _)| *id == arrival.worker).and_then(|(_, slot)| slot.upgrade())
        });
        if slot.is_some_and(|slot| slot.take(arrival.number, arrival.value)) {
            taken += 1;
        } else {
            WORKERS.with(|workers| workers.dropped.set(workers.dropped.get() + 1));
        }
    }
    taken
}

/// How many worker values wait for the answer to their latest request.
pub fn pending_workers() -> usize {
    WORKERS.with(|workers| workers.slots.borrow().iter().filter_map(|(_, slot)| slot.upgrade()).filter(|slot| slot.pending()).count())
}

pub fn dropped_answers() -> u64 {
    WORKERS.with(|workers| workers.dropped.get())
}

/// A value worked out off the interface thread from tracked inputs.
pub struct Worker<T: 'static> {
    state: Reactive<WorkerState<T>>,
    _slot: Rc<dyn WorkerSlot>,
}

impl<T: PartialEq + Clone + Send + 'static> Worker<T> {
    pub fn new<I: PartialEq + Clone + 'static>(
        name: &'static str,
        input: impl Fn() -> I + 'static,
        start: impl Fn(I, WorkRequest<T>) + 'static,
    ) -> Self {
        let state = Reactive::new(WorkerState::Pending(None));
        let id = WORKERS.with(|workers| {
            let id = workers.next_id.get();
            workers.next_id.set(id + 1);
            id
        });
        let node: Rc<dyn WorkerSlot> = Rc::new(WorkerNode {
            id,
            input: Derived::new(name, input),
            start: Box::new(start),
            state: state.clone(),
            requested_at: Cell::new(0),
            latest: Arc::new(AtomicU64::new(0)),
            answered: Cell::new(0),
        });
        WORKERS.with(|workers| workers.slots.borrow_mut().push((id, Rc::downgrade(&node))));
        Self { state, _slot: node }
    }

    pub fn with<R>(&self, read: impl FnOnce(&WorkerState<T>) -> R) -> R {
        self.state.with(read)
    }
}
