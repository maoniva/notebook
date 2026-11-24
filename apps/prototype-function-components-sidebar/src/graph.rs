//! PROTOTYPE. One pull-only graph for one thread (issue 286), with two kinds of handle on it:
//!
//! - **Arena handles** ([`Reactive`], [`Derived`], [`Worker`]): a small `Copy` index into an arena on the interface
//!   thread. Each value belongs to the scope that was current when it was made, and dropping the scope's guard drops
//!   its values. A read after that panics, naming the value, where it was made and the scope it died with.
//! - **Shared handles** ([`rc`]): the first prototype's `Rc` handles, which keep their value alive while any handle is.
//!
//! Both record reads on the same tracker, so one kit serves shapes A and C. Neither handle is `Send`.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

// --- The tracker -------------------------------------------------------------------------------------------------

/// What the graph knows of any value: when it last changed, and for a derived value whether its kept value still
/// equals working it out again.
pub trait Node: Any {
    fn changed_at(&self) -> u64;
    fn check_kept(&self) -> Option<&'static str> {
        None
    }
    fn mark_dropped(&self) {}
    fn as_any(&self) -> &dyn Any;
}

#[derive(Default)]
struct Tracker {
    revision: Cell<u64>,
    reads_of_running: RefCell<Option<Vec<Rc<dyn Node>>>>,
    running: Cell<u32>,
    checked_values: RefCell<Vec<Weak<dyn Node>>>,
    check_reads: Cell<bool>,
}

thread_local! {
    static TRACKER: Tracker = Tracker { revision: Cell::new(1), ..Tracker::default() };
}

fn with_tracker<R>(f: impl FnOnce(&Tracker) -> R) -> R {
    TRACKER.with(f)
}

pub fn revision() -> u64 {
    with_tracker(|tracker| tracker.revision.get())
}

pub fn check_reads(on: bool) {
    with_tracker(|tracker| tracker.check_reads.set(on));
}

/// Works out every live derived value again and panics naming the first whose kept value differs.
pub fn check_every_derived_value() {
    if !with_tracker(|tracker| tracker.check_reads.get()) {
        return;
    }
    let values: Vec<_> = with_tracker(|tracker| {
        tracker.checked_values.borrow_mut().retain(|value| value.strong_count() > 0);
        tracker.checked_values.borrow().iter().filter_map(Weak::upgrade).collect()
    });
    for value in values {
        if let Some(name) = value.check_kept() {
            panic!("the derived value `{name}` kept a value that differs from working it out again: a read went untracked");
        }
    }
}

fn record_read(source: Rc<dyn Node>) {
    with_tracker(|tracker| {
        if let Some(reads) = tracker.reads_of_running.borrow_mut().as_mut()
            && !reads.iter().any(|read| Rc::ptr_eq(read, &source))
        {
            reads.push(source);
        }
    });
}

/// Runs `compute` and gives what it read, for a derived value or for a leaf's measuring.
pub fn run_recording<T>(compute: impl FnOnce() -> T) -> (T, Reads) {
    let outer_setting_up = SETTING_UP.with(|depth| depth.replace(0));
    let outer = with_tracker(|tracker| {
        tracker.running.set(tracker.running.get() + 1);
        tracker.reads_of_running.replace(Some(Vec::new()))
    });
    let value = compute();
    let reads = with_tracker(|tracker| {
        tracker.running.set(tracker.running.get() - 1);
        tracker.reads_of_running.replace(outer).unwrap_or_default()
    });
    SETTING_UP.with(|depth| depth.set(outer_setting_up));
    (value, Reads(reads))
}

pub fn run_untracked<T>(compute: impl FnOnce() -> T) -> T {
    let outer = with_tracker(|tracker| tracker.reads_of_running.replace(None));
    let value = compute();
    with_tracker(|tracker| tracker.reads_of_running.replace(outer));
    value
}

/// The values a run read.
#[derive(Default)]
pub struct Reads(Vec<Rc<dyn Node>>);

impl Reads {
    pub fn changed_since(&self, revision: u64) -> bool {
        self.0.iter().any(|read| read.changed_at() > revision)
    }
}

fn next_stamp() -> u64 {
    with_tracker(|tracker| {
        tracker.revision.set(tracker.revision.get() + 1);
        tracker.revision.get()
    })
}

const DROPPED: u64 = u64::MAX;

pub struct ReactiveNode<T> {
    value: RefCell<T>,
    changed_at: Cell<u64>,
}

impl<T: 'static> Node for ReactiveNode<T> {
    fn changed_at(&self) -> u64 {
        self.changed_at.get()
    }
    fn mark_dropped(&self) {
        self.changed_at.set(DROPPED);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl<T: PartialEq + 'static> ReactiveNode<T> {
    fn new(value: T) -> Self {
        Self { value: RefCell::new(value), changed_at: Cell::new(revision()) }
    }

    fn set(&self, value: T) {
        assert!(with_tracker(|tracker| tracker.running.get()) == 0, "a reactive value was written while a derived value ran");
        if *self.value.borrow() == value {
            return;
        }
        *self.value.borrow_mut() = value;
        self.changed_at.set(next_stamp());
    }
}

thread_local! {
    static DERIVED_ALIVE: Cell<usize> = const { Cell::new(0) };
}

/// How many derived values are alive, of either kind of handle.
pub fn derived_alive() -> usize {
    DERIVED_ALIVE.with(Cell::get)
}

impl<T> Drop for DerivedNode<T> {
    fn drop(&mut self) {
        let _ = DERIVED_ALIVE.try_with(|alive| alive.set(alive.get() - 1));
    }
}

pub struct DerivedNode<T> {
    name: &'static str,
    compute: Box<dyn Fn() -> T>,
    value: RefCell<Option<T>>,
    sources: RefCell<Reads>,
    changed_at: Cell<u64>,
    checked_at: Cell<u64>,
    runs: Cell<u64>,
    dropped: Cell<bool>,
}

impl<T: PartialEq + 'static> DerivedNode<T> {
    fn new(name: &'static str, compute: Box<dyn Fn() -> T>) -> Rc<Self> {
        DERIVED_ALIVE.with(|alive| alive.set(alive.get() + 1));
        let node = Rc::new(Self {
            name,
            compute,
            value: RefCell::new(None),
            sources: RefCell::new(Reads::default()),
            changed_at: Cell::new(0),
            checked_at: Cell::new(0),
            runs: Cell::new(0),
            dropped: Cell::new(false),
        });
        let checked: Rc<dyn Node> = Rc::clone(&node) as Rc<dyn Node>;
        with_tracker(|tracker| tracker.checked_values.borrow_mut().push(Rc::downgrade(&checked)));
        node
    }

    fn bring_up_to_date(&self) -> u64 {
        let now = revision();
        let checked_at = self.checked_at.get();
        if checked_at == now {
            return self.changed_at.get();
        }
        let stale = self.value.borrow().is_none() || self.sources.borrow().changed_since(checked_at);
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

impl<T: PartialEq + 'static> Node for DerivedNode<T> {
    fn changed_at(&self) -> u64 {
        if self.dropped.get() {
            return DROPPED;
        }
        self.bring_up_to_date()
    }

    fn check_kept(&self) -> Option<&'static str> {
        if self.dropped.get() || self.checked_at.get() != revision() {
            return None;
        }
        let again = run_untracked(|| (self.compute)());
        (self.value.borrow().as_ref() != Some(&again)).then_some(self.name)
    }

    fn mark_dropped(&self) {
        self.dropped.set(true);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

// --- The arena and its scopes ------------------------------------------------------------------------------------

struct Slot {
    entry: Option<Rc<dyn Node>>,
    keep: Option<Rc<dyn Any>>,
    generation: u32,
    name: &'static str,
    made_at: &'static Location<'static>,
    scope: u32,
}

struct ScopeData {
    name: String,
    values: Vec<u32>,
    children: Vec<u32>,
    alive: bool,
}

struct Arena {
    slots: RefCell<Vec<Slot>>,
    free: RefCell<VecDeque<u32>>,
    scopes: RefCell<Vec<ScopeData>>,
    current: Cell<u32>,
}

thread_local! {
    static ARENA: Arena = Arena {
        slots: RefCell::new(Vec::new()),
        free: RefCell::new(VecDeque::new()),
        scopes: RefCell::new(vec![ScopeData { name: "root".into(), values: Vec::new(), children: Vec::new(), alive: true }]),
        current: Cell::new(0),
    };
}

/// Where a value lives in the arena. Holding one keeps nothing alive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Id {
    index: u32,
    generation: u32,
    made_at: &'static Location<'static>,
}

thread_local! {
    static SETTING_UP: Cell<u32> = const { Cell::new(0) };
}

/// Runs `f` as a component's set-up, the only time values may be made.
pub fn setting_up<R>(f: impl FnOnce() -> R) -> R {
    let outer = SETTING_UP.with(|depth| depth.replace(1));
    let value = f();
    SETTING_UP.with(|depth| depth.set(outer));
    value
}

fn insert(name: &'static str, made_at: &'static Location<'static>, entry: Rc<dyn Node>, keep: Option<Rc<dyn Any>>) -> Id {
    assert!(
        SETTING_UP.with(Cell::get) > 0,
        "the value `{name}` was made at {made_at} outside a component's set-up, such as in an event handler or while drawing"
    );
    ARENA.with(|arena| {
        let scope = arena.current.get();
        let mut slots = arena.slots.borrow_mut();
        let index = if let Some(index) = arena.free.borrow_mut().pop_front() {
            let slot = &mut slots[index as usize];
            slot.generation += 1;
            slot.entry = Some(entry);
            slot.keep = keep;
            slot.name = name;
            slot.made_at = made_at;
            slot.scope = scope;
            index
        } else {
            slots.push(Slot { entry: Some(entry), keep, generation: 0, name, made_at, scope });
            u32::try_from(slots.len() - 1).expect("fewer than 4 billion values")
        };
        let generation = slots[index as usize].generation;
        arena.scopes.borrow_mut()[scope as usize].values.push(index);
        Id { index, generation, made_at }
    })
}

#[track_caller]
fn entry(id: Id) -> Rc<dyn Node> {
    ARENA.with(|arena| {
        let slots = arena.slots.borrow();
        let slot = &slots[id.index as usize];
        if slot.generation == id.generation
            && let Some(entry) = &slot.entry
        {
            return Rc::clone(entry);
        }
        let read_at = Location::caller();
        if slot.generation == id.generation {
            let scope = arena.scopes.borrow()[slot.scope as usize].name.clone();
            panic!(
                "the value `{}`, made at {}, was read at {read_at} after its scope `{scope}` was dropped",
                slot.name, id.made_at
            );
        }
        panic!("a value made at {} was read at {read_at} after its scope was dropped (its place was reused since)", id.made_at);
    })
}

/// How many values the arena holds now.
pub fn live_values() -> usize {
    ARENA.with(|arena| arena.slots.borrow().iter().filter(|slot| slot.entry.is_some()).count())
}

/// A scope: the owner of the values made while it is current.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope(u32);

/// Dropping it drops its scope's values and those of every scope made inside it.
pub struct ScopeGuard {
    scope: Scope,
    _not_send: PhantomData<*const ()>,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        dispose(self.scope.0);
    }
}

impl Scope {
    pub fn current() -> Self {
        Self(ARENA.with(|arena| arena.current.get()))
    }

    /// Runs `f` with this scope current.
    pub fn run<R>(self, f: impl FnOnce() -> R) -> R {
        let outer = ARENA.with(|arena| arena.current.replace(self.0));
        let value = f();
        ARENA.with(|arena| arena.current.set(outer));
        value
    }
}

/// Makes a scope inside the current one and runs `f` in it. The values `f` makes live until the guard is dropped.
pub fn scope<R>(name: impl Into<String>, f: impl FnOnce() -> R) -> (R, ScopeGuard) {
    let id = ARENA.with(|arena| {
        let mut scopes = arena.scopes.borrow_mut();
        let id = u32::try_from(scopes.len()).expect("fewer than 4 billion scopes");
        scopes.push(ScopeData { name: name.into(), values: Vec::new(), children: Vec::new(), alive: true });
        let parent = arena.current.get() as usize;
        scopes[parent].children.push(id);
        id
    });
    let guard = ScopeGuard { scope: Scope(id), _not_send: PhantomData };
    (guard.scope.run(f), guard)
}

fn dispose(scope: u32) {
    let mut dropped: Vec<Rc<dyn Node>> = Vec::new();
    let mut kept: Vec<Rc<dyn Any>> = Vec::new();
    let _ = ARENA.try_with(|arena| {
        let mut stack = vec![scope];
        while let Some(scope) = stack.pop() {
            let (values, children) = {
                let mut scopes = arena.scopes.borrow_mut();
                let data = &mut scopes[scope as usize];
                if !data.alive {
                    continue;
                }
                data.alive = false;
                (std::mem::take(&mut data.values), std::mem::take(&mut data.children))
            };
            stack.extend(children);
            let mut slots = arena.slots.borrow_mut();
            for index in values {
                let slot = &mut slots[index as usize];
                dropped.extend(slot.entry.take());
                kept.extend(slot.keep.take());
                arena.free.borrow_mut().push_back(index);
            }
        }
    });
    for entry in &dropped {
        entry.mark_dropped();
    }
}

// --- Arena handles -------------------------------------------------------------------------------------------------

/// Reading a value of any kind, so a kit piece can take a handle where it shows one value.
pub trait Readable<T>: 'static {
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R;

    #[track_caller]
    fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }
}

impl<T: 'static, F: Fn() -> T + 'static> Readable<T> for F {
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&self())
    }
}

/// A handle with a plain function applied when read; not kept, so a change of the source is a change of this.
pub struct Mapped<H, S, T> {
    source: H,
    map: fn(&S) -> T,
}

impl<H: Readable<S>, S: 'static, T: 'static> Readable<T> for Mapped<H, S, T> {
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&self.source.with(|source| (self.map)(source)))
    }
}

/// A reactive value in the arena: written by its one writer.
pub struct Reactive<T> {
    id: Id,
    kind: PhantomData<*const T>,
}

impl<T> Clone for Reactive<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Reactive<T> {}
impl<T> PartialEq for Reactive<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<T> std::fmt::Debug for Reactive<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Reactive(made at {})", self.id.made_at)
    }
}

/// What a value in the arena may hold. With the `strict` feature it is data that can cross threads, so no handle
/// (which is not `Send`) can be kept inside a value and outlive its scope that way.
#[cfg(feature = "strict")]
pub trait Data: Send {}
#[cfg(feature = "strict")]
impl<T: Send> Data for T {}
#[cfg(not(feature = "strict"))]
pub trait Data {}
#[cfg(not(feature = "strict"))]
impl<T> Data for T {}

impl<T: PartialEq + Data + 'static> Reactive<T> {
    #[track_caller]
    pub fn new(name: &'static str, value: T) -> Self {
        Self::new_in_kit(name, value)
    }
}

impl<T: PartialEq + 'static> Reactive<T> {
    /// For the kit's own values, which may hold what is not data.
    #[track_caller]
    pub fn new_in_kit(name: &'static str, value: T) -> Self {
        let node: Rc<dyn Node> = Rc::new(ReactiveNode::new(value));
        Self { id: insert(name, Location::caller(), node, None), kind: PhantomData }
    }

    #[track_caller]
    pub fn set(self, value: T) {
        let entry = entry(self.id);
        node_of::<ReactiveNode<T>>(&*entry).set(value);
    }

    #[track_caller]
    pub fn get_untracked(self) -> T
    where
        T: Clone,
    {
        let entry = entry(self.id);
        node_of::<ReactiveNode<T>>(&*entry).value.borrow().clone()
    }

    #[must_use]
    pub const fn map<U>(self, map: fn(&T) -> U) -> Mapped<Self, T, U> {
        Mapped { source: self, map }
    }
}

fn node_of<N: 'static>(entry: &dyn Node) -> &N {
    entry.as_any().downcast_ref::<N>().expect("a handle of the right kind")
}

impl<T: PartialEq + 'static> Readable<T> for Reactive<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let entry = entry(self.id);
        record_read(Rc::clone(&entry));
        read(&node_of::<ReactiveNode<T>>(&*entry).value.borrow())
    }
}

/// A derived value in the arena: worked out from others and kept until one of them changes.
pub struct Derived<T> {
    id: Id,
    kind: PhantomData<*const T>,
}

impl<T> Clone for Derived<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Derived<T> {}

impl<T: PartialEq + 'static> Derived<T> {
    /// For the kit's own derived values, which may hold what is not data, such as a drawing.
    #[track_caller]
    pub fn new_in_kit(name: &'static str, compute: impl Fn() -> T + 'static) -> Self {
        let node: Rc<dyn Node> = DerivedNode::new(name, Box::new(compute));
        Self { id: insert(name, Location::caller(), node, None), kind: PhantomData }
    }

    #[track_caller]
    pub fn changed_at(self) -> u64 {
        entry(self.id).changed_at()
    }

    #[track_caller]
    pub fn runs(self) -> u64 {
        node_of::<DerivedNode<T>>(&*entry(self.id)).runs.get()
    }
}

impl<T: PartialEq + 'static> Readable<T> for Derived<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let entry = entry(self.id);
        let node = node_of::<DerivedNode<T>>(&*entry);
        node.bring_up_to_date();
        record_read(Rc::clone(&entry));
        read(node.value.borrow().as_ref().expect("brought up to date"))
    }
}

/// Makes a derived value in the current scope.
#[track_caller]
pub fn derived<T: PartialEq + Data + 'static>(name: &'static str, compute: impl Fn() -> T + 'static) -> Derived<T> {
    Derived::new_in_kit(name, compute)
}

/// A worker value in the arena.
pub struct Worker<T> {
    id: Id,
    kind: PhantomData<*const T>,
}

impl<T> Clone for Worker<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Worker<T> {}

impl<T: PartialEq + Clone + Send + 'static> Readable<WorkerState<T>> for Worker<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&WorkerState<T>) -> R) -> R {
        let entry = entry(self.id);
        record_read(Rc::clone(&entry));
        read(&node_of::<ReactiveNode<WorkerState<T>>>(&*entry).value.borrow())
    }
}

/// Makes a worker value in the current scope: `input` is tracked, and `start` sends the work away with it.
#[track_caller]
pub fn worker<I: PartialEq + Clone + 'static, T: PartialEq + Clone + Send + 'static>(
    name: &'static str,
    input: impl Fn() -> I + 'static,
    start: impl Fn(I, WorkRequest<T>) + 'static,
) -> Worker<T> {
    let made = rc::Worker::new(name, input, start);
    let state: Rc<dyn Node> = Rc::clone(&made.state.node) as Rc<dyn Node>;
    let keep: Rc<dyn Any> = Rc::new(made);
    Worker { id: insert(name, Location::caller(), state, Some(keep)), kind: PhantomData }
}

// --- Shared handles, for shape C -----------------------------------------------------------------------------------

pub mod rc {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{DerivedNode, Mapped, Node, Readable, ReactiveNode, WORKERS, WorkRequest, WorkerSlot, WorkerState, record_read, run_untracked};

    /// A reactive value that lives while any handle to it does.
    pub struct Reactive<T: 'static> {
        pub(super) node: Rc<ReactiveNode<T>>,
    }

    impl<T> Clone for Reactive<T> {
        fn clone(&self) -> Self {
            Self { node: Rc::clone(&self.node) }
        }
    }

    impl<T: PartialEq + 'static> Reactive<T> {
        pub fn new(value: T) -> Self {
            Self { node: Rc::new(ReactiveNode::new(value)) }
        }

        pub fn set(&self, value: T) {
            self.node.set(value);
        }

        pub fn get_untracked(&self) -> T
        where
            T: Clone,
        {
            self.node.value.borrow().clone()
        }

        /// Clones the handle, so the screen need not.
        #[must_use]
        pub fn map<U>(&self, map: fn(&T) -> U) -> Mapped<Self, T, U> {
            Mapped { source: self.clone(), map }
        }
    }

    impl<T: PartialEq + 'static> Readable<T> for Reactive<T> {
        fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
            record_read(Rc::clone(&self.node) as Rc<dyn Node>);
            read(&self.node.value.borrow())
        }
    }

    impl<T> PartialEq for Reactive<T> {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.node, &other.node)
        }
    }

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
            Self { node: DerivedNode::new(name, Box::new(compute)) }
        }
    }

    impl<T> PartialEq for Derived<T> {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.node, &other.node)
        }
    }

    impl<T: PartialEq + 'static> Readable<T> for Derived<T> {
        fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
            self.node.bring_up_to_date();
            record_read(Rc::clone(&self.node) as Rc<dyn Node>);
            read(self.node.value.borrow().as_ref().expect("brought up to date"))
        }
    }

    pub(super) struct WorkerNode<I: 'static, T: 'static> {
        pub(super) id: u64,
        pub(super) input: Derived<I>,
        pub(super) start: Box<dyn Fn(I, WorkRequest<T>)>,
        pub(super) state: Reactive<WorkerState<T>>,
        pub(super) requested_at: Cell<u64>,
        pub(super) latest: Arc<AtomicU64>,
        pub(super) answered: Cell<u64>,
    }

    impl<I: PartialEq + Clone, T: PartialEq + Clone + Send> WorkerSlot for WorkerNode<I, T> {
        fn refresh(&self) {
            let changed_at = self.input.node.changed_at();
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

        fn take(&self, number: u64, value: Box<dyn std::any::Any + Send>) -> bool {
            if number != self.latest.load(Ordering::Relaxed) {
                return false;
            }
            let Ok(value) = value.downcast::<T>() else { return false };
            self.answered.set(number);
            self.state.set(WorkerState::Ready(*value));
            true
        }
    }

    /// A worker value that lives while any handle to it does.
    pub struct Worker<T: 'static> {
        pub(super) state: Reactive<WorkerState<T>>,
        _slot: Rc<dyn WorkerSlot>,
    }

    impl<T> Clone for Worker<T> {
        fn clone(&self) -> Self {
            Self { state: self.state.clone(), _slot: Rc::clone(&self._slot) }
        }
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
    }

    impl<T: PartialEq + Clone + Send + 'static> Readable<WorkerState<T>> for Worker<T> {
        fn with<R>(&self, read: impl FnOnce(&WorkerState<T>) -> R) -> R {
            self.state.with(read)
        }
    }
}

// --- Worker values -------------------------------------------------------------------------------------------------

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
    kind: PhantomData<fn(T)>,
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

pub fn wake_workers_with(wake: impl Fn() + Send + Sync + 'static) {
    WORKERS.with(|workers| *workers.wake.lock().unwrap() = Arc::new(wake));
}

/// Starts the work of every worker value whose inputs changed, then takes in any answer already there.
pub fn refresh_workers() {
    let slots: Vec<_> = WORKERS.with(|workers| {
        workers.slots.borrow_mut().retain(|(_, slot)| slot.strong_count() > 0);
        workers.slots.borrow().iter().filter_map(|(_, slot)| slot.upgrade()).collect()
    });
    for slot in slots {
        slot.refresh();
    }
}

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

pub fn pending_workers() -> usize {
    WORKERS.with(|workers| workers.slots.borrow().iter().filter_map(|(_, slot)| slot.upgrade()).filter(|slot| slot.pending()).count())
}

pub fn dropped_answers() -> u64 {
    WORKERS.with(|workers| workers.dropped.get())
}
