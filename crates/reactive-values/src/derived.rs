use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::arena::{self, DROPPED, Node, ValueId};
use crate::graph::{self, Sources, record_read, run_recording};
use crate::reactive::ValueData;
use crate::read::{Mapped, Readable};

struct DerivedNode<T> {
    name: &'static str,
    compute: Box<dyn Fn() -> T>,
    value: RefCell<Option<T>>,
    sources: RefCell<Sources>,
    changed_at: Cell<u64>,
    up_to_date_at: Cell<u64>,
    runs: Cell<u64>,
    dropped: Cell<bool>,
}

impl<T: PartialEq + 'static> DerivedNode<T> {
    fn bring_up_to_date(&self) -> u64 {
        let now = graph::revision();
        let up_to_date_at = self.up_to_date_at.get();
        if up_to_date_at == now {
            return self.changed_at.get();
        }
        let stale =
            self.value.borrow().is_none() || self.sources.borrow().changed_since(up_to_date_at);
        if stale {
            let (value, sources) = run_recording(self.name, &self.compute);
            self.runs.set(self.runs.get() + 1);
            *self.sources.borrow_mut() = sources;
            if self.value.borrow().as_ref() != Some(&value) {
                *self.value.borrow_mut() = Some(value);
                self.changed_at.set(now);
            }
        }
        self.up_to_date_at.set(now);
        self.changed_at.get()
    }
}

impl<T: PartialEq + 'static> Node for DerivedNode<T> {
    fn changed_at(&self) -> u64 {
        if self.dropped.get() {
            DROPPED
        } else {
            self.bring_up_to_date()
        }
    }

    fn differs_when_worked_out_again(&self) -> Option<&'static str> {
        if self.dropped.get() || self.up_to_date_at.get() != graph::revision() {
            return None;
        }
        let (again, _sources) = run_recording(self.name, &self.compute);
        (self.value.borrow().as_ref() != Some(&again)).then_some(self.name)
    }

    fn mark_dropped(&self) {
        self.dropped.set(true);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A handle to a derived value: worked out from others when read, and kept until a source it read changes.
pub struct Derived<T> {
    id: ValueId,
    kind: PhantomData<*const T>,
}

impl<T> Clone for Derived<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Derived<T> {}

impl<T> PartialEq for Derived<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> std::fmt::Debug for Derived<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Derived(made at {})", self.id.made_at())
    }
}

/// Makes a derived value named `name` in the current scope, worked out by `compute`. Nothing runs until it is read.
/// Panics outside a set-up, naming it and the line.
#[track_caller]
#[must_use]
pub fn derived<T: PartialEq + ValueData + 'static>(
    name: &'static str,
    compute: impl Fn() -> T + 'static,
) -> Derived<T> {
    derived_for_kit(name, compute)
}

/// Makes a derived value that need not hold data, for the interface kit's own values, such as a drawing. Screen code
/// calls [`derived`].
#[track_caller]
#[must_use]
pub fn derived_for_kit<T: PartialEq + 'static>(
    name: &'static str,
    compute: impl Fn() -> T + 'static,
) -> Derived<T> {
    let node: Rc<dyn Node> = Rc::new(DerivedNode {
        name,
        compute: Box::new(compute),
        value: RefCell::new(None),
        sources: RefCell::new(Sources::default()),
        changed_at: Cell::new(0),
        up_to_date_at: Cell::new(0),
        runs: Cell::new(0),
        dropped: Cell::new(false),
    });
    Derived {
        id: arena::insert(name, Location::caller(), node),
        kind: PhantomData,
    }
}

impl<T: PartialEq + 'static> Derived<T> {
    /// The stamp of the value's last change, bringing it up to date first.
    #[track_caller]
    #[must_use]
    pub fn changed_at(self) -> u64 {
        arena::node(self.id, Location::caller()).changed_at()
    }

    /// This handle with a plain function applied at each read, worked out again each time and not kept.
    #[must_use]
    pub const fn map<U>(self, map: fn(&T) -> U) -> Mapped<Self, T, U> {
        Mapped::new(self, map)
    }

    /// How many times its function has run, which tells whether a view's drawing ran for a frame.
    #[track_caller]
    #[must_use]
    pub fn runs(self) -> u64 {
        derived_node::<T>(&*arena::node(self.id, Location::caller()))
            .runs
            .get()
    }
}

impl<T: PartialEq + 'static> Readable<T> for Derived<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let node = arena::node(self.id, Location::caller());
        let derived = derived_node::<T>(&*node);
        derived.bring_up_to_date();
        record_read(&node);
        read(
            derived
                .value
                .borrow()
                .as_ref()
                .expect("a derived value brought up to date holds its result"),
        )
    }
}

fn derived_node<T: 'static>(node: &dyn Node) -> &DerivedNode<T> {
    node.as_any()
        .downcast_ref()
        .expect("a handle names a value of its own type")
}
