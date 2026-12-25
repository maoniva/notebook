use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::arena::{self, ArenaValue, DROPPED, ValueId};
use crate::gathered_reads::{GatheredReads, LastGathering};
use crate::graph::{self, next_stamp, record_read, refuse_write_while_running};
use crate::read::{Mapped, Readable};
use crate::set_up::file_and_line;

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

struct ReactiveNode<T> {
    name: &'static str,
    value: RefCell<T>,
    changed_at: Cell<u64>,
    last_gathering: LastGathering,
}

impl<T: 'static> ArenaValue for ReactiveNode<T> {
    fn changed_at(&self) -> u64 {
        self.changed_at.get()
    }

    fn differs_when_worked_out_again(&self) -> Option<&'static str> {
        None
    }

    fn gather_written_reads(self: Rc<Self>, gathered: &mut GatheredReads) {
        if self.last_gathering.is_first_reach_of(gathered) {
            gathered.push(self);
        }
    }

    fn mark_dropped(&self) {
        self.changed_at.set(DROPPED);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A handle to a reactive value: a value written through [`Reactive::set`], whose readers are tracked.
pub struct Reactive<T> {
    id: ValueId,
    value_type: PhantomData<*const T>,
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
    /// Makes a reactive value that need not hold data, for the interface kit's own values. Screen code calls
    /// [`Reactive::new`].
    #[track_caller]
    #[must_use]
    pub fn new_for_kit(name: &'static str, value: T) -> Self {
        let node: Rc<dyn ArenaValue> = Rc::new(ReactiveNode {
            name,
            value: RefCell::new(value),
            changed_at: Cell::new(graph::revision()),
            last_gathering: LastGathering::default(),
        });
        Self {
            id: arena::insert(name, Location::caller(), node),
            value_type: PhantomData,
        }
    }

    /// Writes the value. A value equal to the one held changes nothing; any other takes a new stamp.
    ///
    /// # Panics
    ///
    /// When the value's scope was dropped; inside a read of the same value; and in a debug build while a derived value
    /// runs. Each names the value and the line.
    #[track_caller]
    pub fn set(self, value: T) {
        self.write_at(Location::caller(), |held| {
            let changed = *held != value;
            if changed {
                *held = value;
            }
            changed
        });
    }

    /// Writes the value `build` gives when `unchanged` says the value held is not already it, which lets a value kept
    /// elsewhere be compared in place and built only when it changed. A built value equal to the one held changes
    /// nothing; any other takes a new stamp.
    ///
    /// # Panics
    ///
    /// As [`Reactive::set`]. `unchanged` and `build` run while the value is held for the write, so either reading
    /// the same value panics too, with the cell's own message, which names neither the value nor the line.
    #[track_caller]
    pub fn set_when_changed(self, unchanged: impl FnOnce(&T) -> bool, build: impl FnOnce() -> T) {
        self.write_at(Location::caller(), |held| {
            if unchanged(held) {
                return false;
            }
            let value = build();
            let changed = *held != value;
            if changed {
                *held = value;
            }
            changed
        });
    }

    fn write_at(self, written_at: &'static Location<'static>, write: impl FnOnce(&mut T) -> bool) {
        let node = arena::arena_value(self.id, written_at);
        let reactive = arena::arena_value_as::<ReactiveNode<T>>(&*node);
        refuse_write_while_running(reactive.name, written_at);
        let Ok(mut held) = reactive.value.try_borrow_mut() else {
            panic!(
                "the value `{}` was written at {} while it was being read",
                reactive.name,
                file_and_line(written_at)
            );
        };
        let changed = write(&mut held);
        drop(held);
        if changed {
            reactive.changed_at.set(next_stamp());
        }
    }

    /// Whether the value is still held, its scope not dropped; a read of a value that is not panics.
    #[must_use]
    pub fn is_live(self) -> bool {
        arena::is_live(self.id)
    }

    /// The stamp of the value's last change.
    #[track_caller]
    #[must_use]
    pub fn changed_at(self) -> u64 {
        arena::arena_value(self.id, Location::caller()).changed_at()
    }

    /// This handle with a plain function applied at each read, worked out again each time and not kept.
    #[must_use]
    pub const fn map<U>(self, map: fn(&T) -> U) -> Mapped<Self, T, U> {
        Mapped::new(self, map)
    }

    /// A copy of the value that no derived value records as read, for the interface kit. Inside a derived value it is
    /// a missed read, which the check switch finds; screen code reads through [`Readable`].
    #[track_caller]
    #[must_use]
    pub fn get_untracked_for_kit(self) -> T
    where
        T: Clone,
    {
        let node = arena::arena_value(self.id, Location::caller());
        arena::arena_value_as::<ReactiveNode<T>>(&*node)
            .value
            .borrow()
            .clone()
    }
}

impl<T: PartialEq + 'static> Readable<T> for Reactive<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let node = arena::arena_value(self.id, Location::caller());
        record_read(&node);
        read(
            &arena::arena_value_as::<ReactiveNode<T>>(&*node)
                .value
                .borrow(),
        )
    }
}
