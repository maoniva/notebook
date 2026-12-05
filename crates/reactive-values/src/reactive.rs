use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::arena::{self, DROPPED, Node, ValueId};
use crate::graph::{self, next_stamp, record_read, refuse_write_while_running};
use crate::read::{Mapped, Readable};

/// What a value made by screen code may hold: data that can cross threads. A handle is not `Send`, so no handle can be
/// kept inside a value and outlive its scope that way.
#[diagnostic::on_unimplemented(
    message = "a value holds data, not a handle: `{Self}` is not `Send`",
    label = "a value holds data, not a handle",
    note = "a handle is not `Send`; keep a handle in a closure, the props or the children of its own scope, and use `Arc` in place of `Rc`"
)]
pub trait ValueData: Send {}

#[diagnostic::do_not_recommend]
impl<T: Send> ValueData for T {}

pub struct ReactiveNode<T> {
    name: &'static str,
    value: RefCell<T>,
    changed_at: Cell<u64>,
}

impl<T: 'static> Node for ReactiveNode<T> {
    fn changed_at(&self) -> u64 {
        self.changed_at.get()
    }

    fn differs_when_worked_out_again(&self) -> Option<&'static str> {
        None
    }

    fn mark_dropped(&self) {
        self.changed_at.set(DROPPED);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A handle to a reactive value: a value written by its one writer, whose readers are tracked.
pub struct Reactive<T> {
    id: ValueId,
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
        write!(f, "Reactive(made at {})", self.id.made_at())
    }
}

impl<T: PartialEq + ValueData + 'static> Reactive<T> {
    /// Makes a reactive value named `name` in the current scope. Panics outside a set-up, naming it and the line.
    #[track_caller]
    #[must_use]
    pub fn new(name: &'static str, value: T) -> Self {
        Self::new_for_kit(name, value)
    }
}

impl<T: PartialEq + 'static> Reactive<T> {
    /// Makes a reactive value that need not hold data, for the interface kit's own values, such as a layout. Screen
    /// code calls [`Reactive::new`].
    #[track_caller]
    #[must_use]
    pub fn new_for_kit(name: &'static str, value: T) -> Self {
        let node: Rc<dyn Node> = Rc::new(ReactiveNode {
            name,
            value: RefCell::new(value),
            changed_at: Cell::new(graph::revision()),
        });
        Self {
            id: arena::insert(name, Location::caller(), node),
            kind: PhantomData,
        }
    }

    /// Writes the value. A value equal to the one held changes nothing; any other takes a new stamp. Panics in a debug
    /// build while a derived value runs.
    #[track_caller]
    pub fn set(self, value: T) {
        let written_at = Location::caller();
        let node = arena::node(self.id, written_at);
        let reactive = reactive_node::<T>(&*node);
        refuse_write_while_running(reactive.name, written_at);
        if *reactive.value.borrow() == value {
            return;
        }
        *reactive.value.borrow_mut() = value;
        reactive.changed_at.set(next_stamp());
    }

    /// The stamp of the value's last change.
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

    /// A copy of the value that no derived value records as read.
    #[track_caller]
    #[must_use]
    pub fn get_untracked(self) -> T
    where
        T: Clone,
    {
        let node = arena::node(self.id, Location::caller());
        reactive_node::<T>(&*node).value.borrow().clone()
    }
}

impl<T: PartialEq + 'static> Readable<T> for Reactive<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let node = arena::node(self.id, Location::caller());
        record_read(&node);
        read(&reactive_node::<T>(&*node).value.borrow())
    }
}

fn reactive_node<T: 'static>(node: &dyn Node) -> &ReactiveNode<T> {
    node.as_any()
        .downcast_ref()
        .expect("a handle names a value of its own type")
}
