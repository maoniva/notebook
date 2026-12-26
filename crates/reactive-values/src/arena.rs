use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::gathered_reads::GatheredReads;
use crate::graph;
use crate::set_up::{self, file_and_line};

/// What the graph knows of any value in the arena.
pub trait ArenaValue: Any {
    /// The stamp of the value's last change, worked out again first for a derived value; `u64::MAX` once dropped.
    fn changed_at(&self) -> u64;
    /// For a derived value that is up to date, the value's name when working it out again gives another result.
    fn differs_when_worked_out_again(&self) -> Option<&'static str>;
    /// For a derived value, how many times its function has run.
    fn runs_when_derived(&self) -> Option<u64> {
        None
    }
    /// Adds the reactive values and worker values it was last worked out from, or itself when it is one, unless the
    /// gathering reached it already.
    fn gather_written_reads(self: Rc<Self>, gathered: &mut GatheredReads);
    fn mark_dropped(&self);
    fn as_any(&self) -> &dyn Any;
}

pub const DROPPED: u64 = u64::MAX;

struct Place {
    node: Option<Rc<dyn ArenaValue>>,
    generation: u32,
    name: &'static str,
    scope_name: Rc<str>,
}

struct ScopeData {
    name: Rc<str>,
    generation: u32,
    parent: Option<u32>,
    values: Vec<u32>,
    children: Vec<u32>,
    alive: bool,
}

struct Arena {
    places: RefCell<Vec<Place>>,
    free_places: RefCell<VecDeque<u32>>,
    scopes: RefCell<Vec<ScopeData>>,
    free_scopes: RefCell<Vec<u32>>,
    current_scope: Cell<u32>,
}

const THREAD_SCOPE: u32 = 0;

thread_local! {
    static ARENA: Arena = Arena {
        places: RefCell::new(Vec::new()),
        free_places: RefCell::new(VecDeque::new()),
        scopes: RefCell::new(vec![ScopeData {
            name: Rc::from("the thread"),
            generation: 0,
            parent: None,
            values: Vec::new(),
            children: Vec::new(),
            alive: true,
        }]),
        free_scopes: RefCell::new(Vec::new()),
        current_scope: Cell::new(THREAD_SCOPE),
    };
}

/// Where a value lives in the arena, and where it was made. Holding one keeps nothing alive.
#[derive(Clone, Copy)]
pub struct ValueId {
    index: u32,
    generation: u32,
    made_at: &'static Location<'static>,
}

impl ValueId {
    pub const fn made_at(self) -> &'static Location<'static> {
        self.made_at
    }
}

impl PartialEq for ValueId {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

/// Puts `node` in the current scope. Panics outside a set-up.
pub fn insert(
    name: &'static str,
    made_at: &'static Location<'static>,
    node: Rc<dyn ArenaValue>,
) -> ValueId {
    set_up::refuse_outside_set_up(name, made_at);
    ARENA.with(|arena| {
        let scope = arena.current_scope.get();
        let mut scopes = arena.scopes.borrow_mut();
        let scope_name = Rc::clone(&scopes[scope as usize].name);
        let mut places = arena.places.borrow_mut();
        let index = if let Some(index) = arena.free_places.borrow_mut().pop_front() {
            let slot = &mut places[index as usize];
            *slot = Place {
                node: Some(node),
                generation: slot.generation + 1,
                name,
                scope_name,
            };
            index
        } else {
            places.push(Place {
                node: Some(node),
                generation: 0,
                name,
                scope_name,
            });
            u32::try_from(places.len() - 1).expect("fewer than 4 billion values in the arena")
        };
        scopes[scope as usize].values.push(index);
        ValueId {
            index,
            generation: places[index as usize].generation,
            made_at,
        }
    })
}

/// The value `id` names. Panics naming the value, both places and the scope when its scope was dropped.
pub fn arena_value(id: ValueId, read_at: &'static Location<'static>) -> Rc<dyn ArenaValue> {
    ARENA.with(|arena| {
        let places = arena.places.borrow();
        let place = &places[id.index as usize];
        match &place.node {
            Some(node) if place.generation == id.generation => Rc::clone(node),
            _ => refuse_dead_read(place, id, read_at),
        }
    })
}

#[cold]
#[inline(never)]
fn refuse_dead_read(place: &Place, id: ValueId, read_at: &'static Location<'static>) -> ! {
    assert!(
        place.generation != id.generation,
        "the value `{}`, made at {}, was read at {} after its scope `{}` was dropped",
        place.name,
        file_and_line(id.made_at),
        file_and_line(read_at),
        place.scope_name
    );
    panic!(
        "a value made at {} was read at {} after its scope was dropped, and its place in the arena was used again",
        file_and_line(id.made_at),
        file_and_line(read_at)
    );
}

/// Whether the value `id` names is still held: its scope was not dropped.
pub fn is_live(id: ValueId) -> bool {
    ARENA.with(|arena| {
        let places = arena.places.borrow();
        let slot = &places[id.index as usize];
        slot.node.is_some() && slot.generation == id.generation
    })
}

/// The value behind a handle, as the type of value the handle names.
pub fn arena_value_as<N: 'static>(node: &dyn ArenaValue) -> &N {
    node.as_any()
        .downcast_ref()
        .expect("a handle names a value of its own type")
}

/// Every value the arena holds now.
pub fn live_arena_values() -> Vec<Rc<dyn ArenaValue>> {
    ARENA.with(|arena| {
        arena
            .places
            .borrow()
            .iter()
            .filter_map(|slot| slot.node.clone())
            .collect()
    })
}

/// How many times a derived value named `name` has run, or `None` when the thread's arena holds none, for tests.
///
/// A run to the same result changes nothing else. Which of several values with the name answers is not fixed.
#[must_use]
pub fn derived_value_runs(name: &str) -> Option<u64> {
    ARENA.with(|arena| {
        arena
            .places
            .borrow()
            .iter()
            .filter(|place| place.name == name)
            .find_map(|place| place.node.as_ref()?.runs_when_derived())
    })
}

/// How many values the thread's arena holds now, in every scope.
#[must_use]
pub fn live_values() -> usize {
    ARENA.with(|arena| {
        arena
            .places
            .borrow()
            .iter()
            .filter(|slot| slot.node.is_some())
            .count()
    })
}

/// The owner of a scope: dropping it drops the scope's values and every scope made inside it.
pub struct ScopeOwner {
    index: u32,
    generation: u32,
    not_send: PhantomData<*const ()>,
}

impl std::fmt::Debug for ScopeOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScopeOwner")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl Drop for ScopeOwner {
    fn drop(&mut self) {
        drop_scope(self.index, self.generation);
    }
}

struct CurrentScopeRestored {
    outer: u32,
}

impl Drop for CurrentScopeRestored {
    fn drop(&mut self) {
        let _thread_ending = ARENA.try_with(|arena| arena.current_scope.set(self.outer));
    }
}

/// Makes a scope named `name` inside the current one and runs `set_up` in it as a set-up.
///
/// The values `set_up` makes belong to the scope, and live until its owner is dropped.
///
/// # Panics
///
/// While a derived value runs, naming the scope, the line and the derived value: values are made only during a set-up.
#[track_caller]
pub fn scope<R>(name: impl Into<String>, set_up: impl FnOnce() -> R) -> (R, ScopeOwner) {
    let name = name.into();
    if let Some(running) = graph::running_derived_value() {
        panic!(
            "the scope `{name}` was made at {} while the derived value `{running}` ran: values are made only during a \
             set-up",
            file_and_line(Location::caller())
        );
    }
    let owner = new_scope(Rc::from(name));
    let current = CurrentScopeRestored {
        outer: ARENA.with(|arena| arena.current_scope.replace(owner.index)),
    };
    let made = set_up::as_set_up(set_up);
    drop(current);
    (made, owner)
}

/// A copyable name for a scope, which keeps nothing alive, for the interface kit to run a set-up in that scope later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeId {
    index: u32,
    generation: u32,
    not_send: PhantomData<*const ()>,
}

/// The scope that is current now: the thread's own outside every set-up.
#[must_use]
pub fn current_scope_id() -> ScopeId {
    ARENA.with(|arena| {
        let index = arena.current_scope.get();
        ScopeId {
            index,
            generation: arena.scopes.borrow()[index as usize].generation,
            not_send: PhantomData,
        }
    })
}

/// Runs `set_up` as a set-up with `scope` current, so that the values and scopes it makes belong to `scope`. The
/// interface kit sets up a view this way when it mounts it after the set-up that built it.
///
/// # Panics
///
/// When `scope` was dropped, naming it; and while a derived value runs, as [`scope`] does.
#[track_caller]
pub fn set_up_in_scope_for_kit<R>(scope: ScopeId, set_up: impl FnOnce() -> R) -> R {
    if let Some(running) = graph::running_derived_value() {
        panic!(
            "a set-up was run at {} while the derived value `{running}` ran: values are made only during a set-up",
            file_and_line(Location::caller())
        );
    }
    ARENA.with(|arena| {
        let scopes = arena.scopes.borrow();
        let data = &scopes[scope.index as usize];
        assert!(
            data.generation == scope.generation,
            "a set-up was run in a scope after it was dropped, and its place was used again"
        );
        assert!(
            data.alive,
            "a set-up was run in the scope `{}` after it was dropped",
            data.name
        );
    });
    let current = CurrentScopeRestored {
        outer: ARENA.with(|arena| arena.current_scope.replace(scope.index)),
    };
    let made = set_up::as_set_up(set_up);
    drop(current);
    made
}

fn new_scope(name: Rc<str>) -> ScopeOwner {
    ARENA.with(|arena| {
        let parent = arena.current_scope.get();
        let mut scopes = arena.scopes.borrow_mut();
        let index = if let Some(index) = arena.free_scopes.borrow_mut().pop() {
            let data = &mut scopes[index as usize];
            *data = ScopeData {
                name,
                generation: data.generation + 1,
                parent: Some(parent),
                values: Vec::new(),
                children: Vec::new(),
                alive: true,
            };
            index
        } else {
            let data = ScopeData {
                name,
                generation: 0,
                parent: Some(parent),
                values: Vec::new(),
                children: Vec::new(),
                alive: true,
            };
            scopes.push(data);
            u32::try_from(scopes.len() - 1).expect("fewer than 4 billion scopes")
        };
        scopes[parent as usize].children.push(index);
        ScopeOwner {
            index,
            generation: scopes[index as usize].generation,
            not_send: PhantomData,
        }
    })
}

fn drop_scope(index: u32, generation: u32) {
    let mut dropped: Vec<Rc<dyn ArenaValue>> = Vec::new();
    let _thread_ending = ARENA.try_with(|arena| {
        let mut scopes = arena.scopes.borrow_mut();
        let data = &scopes[index as usize];
        if data.generation != generation || !data.alive {
            return;
        }
        if let Some(parent) = data.parent {
            scopes[parent as usize]
                .children
                .retain(|child| *child != index);
        }
        let mut stack = vec![index];
        while let Some(scope) = stack.pop() {
            let data = &mut scopes[scope as usize];
            data.alive = false;
            stack.append(&mut data.children);
            let values = std::mem::take(&mut data.values);
            arena.free_scopes.borrow_mut().push(scope);
            let mut places = arena.places.borrow_mut();
            for value in values {
                dropped.extend(places[value as usize].node.take());
                arena.free_places.borrow_mut().push_back(value);
            }
        }
    });
    for node in &dropped {
        node.mark_dropped();
    }
    if !dropped.is_empty() {
        graph::stamp_dropped_values();
    }
}
