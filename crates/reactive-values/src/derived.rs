use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use crate::arena::{self, ArenaValue, DROPPED, ValueId};
use crate::gathered_reads::{GatheredReads, LastGathering};
use crate::graph::{self, Sources, record_read, run_again_for_check, run_recording};
use crate::reactive::ValueData;
use crate::read::{Mapped, Readable};
use crate::set_up::file_and_line;

struct DerivedNode<T> {
    name: &'static str,
    compute: Box<dyn Fn() -> T>,
    value: RefCell<Option<T>>,
    sources: RefCell<Sources>,
    changed_at: Cell<u64>,
    up_to_date_at: Cell<u64>,
    runs: Cell<u64>,
    dropped: Cell<bool>,
    running: Cell<bool>,
    last_gathering: LastGathering,
}

struct RunningFlagCleared<'node> {
    running: &'node Cell<bool>,
}

impl Drop for RunningFlagCleared<'_> {
    fn drop(&mut self) {
        self.running.set(false);
    }
}

impl<T: PartialEq + 'static> DerivedNode<T> {
    fn bring_up_to_date(&self, read_at: Option<&'static Location<'static>>) -> u64 {
        let now = graph::revision();
        let up_to_date_at = self.up_to_date_at.get();
        if up_to_date_at == now {
            return self.changed_at.get();
        }
        let stale =
            self.value.borrow().is_none() || self.sources.borrow().changed_since(up_to_date_at);
        if stale {
            assert!(
                !self.running.replace(true),
                "the derived value `{}` was read while it ran: derived values that read each other make a cycle",
                self.name
            );
            let ended = RunningFlagCleared {
                running: &self.running,
            };
            let (value, sources) = run_recording(self.name, &self.compute);
            drop(ended);
            self.runs.set(self.runs.get() + 1);
            *self.sources.borrow_mut() = sources;
            let Ok(mut kept) = self.value.try_borrow_mut() else {
                let at = read_at.map_or_else(String::new, |read_at| {
                    format!(" at {}", file_and_line(read_at))
                });
                panic!(
                    "the derived value `{}` was worked out again{at} while it was being read",
                    self.name
                );
            };
            if kept.as_ref() != Some(&value) {
                *kept = Some(value);
                self.changed_at.set(now);
            }
        }
        self.up_to_date_at.set(graph::revision());
        self.changed_at.get()
    }
}

impl<T: PartialEq + 'static> ArenaValue for DerivedNode<T> {
    fn changed_at(&self) -> u64 {
        if self.dropped.get() {
            DROPPED
        } else {
            self.bring_up_to_date(None)
        }
    }

    fn differs_when_worked_out_again(&self) -> Option<&'static str> {
        if self.dropped.get() || self.up_to_date_at.get() != graph::revision() {
            return None;
        }
        let (again, _sources) = run_again_for_check(self.name, &self.compute);
        (self.value.borrow().as_ref() != Some(&again)).then_some(self.name)
    }

    fn runs_when_derived(&self) -> Option<u64> {
        Some(self.runs.get())
    }

    fn gather_written_reads(self: Rc<Self>, gathered: &mut GatheredReads) {
        if self.last_gathering.is_first_reach_of(gathered) {
            self.sources.borrow().gather_written_reads(gathered);
        }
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
    value_type: PhantomData<*const T>,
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

/// Makes a derived value that need not hold data, for the interface kit's own values. Screen code calls
/// [`derived`].
#[track_caller]
#[must_use]
pub fn derived_for_kit<T: PartialEq + 'static>(
    name: &'static str,
    compute: impl Fn() -> T + 'static,
) -> Derived<T> {
    let node: Rc<dyn ArenaValue> = Rc::new(DerivedNode {
        name,
        compute: Box::new(compute),
        value: RefCell::new(None),
        sources: RefCell::new(Sources::default()),
        changed_at: Cell::new(0),
        up_to_date_at: Cell::new(0),
        runs: Cell::new(0),
        dropped: Cell::new(false),
        running: Cell::new(false),
        last_gathering: LastGathering::default(),
    });
    Derived {
        id: arena::insert(name, Location::caller(), node),
        value_type: PhantomData,
    }
}

impl<T: PartialEq + 'static> Derived<T> {
    pub(crate) const fn id(self) -> ValueId {
        self.id
    }

    /// The stamp of the value's last change, bringing it up to date first.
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

    /// The newest stamp among the values its last run read, or 0 when it read none: the stamp of the newest data its
    /// result was worked out from.
    #[track_caller]
    #[must_use]
    pub fn newest_read_stamp(self) -> u64 {
        arena::arena_value_as::<DerivedNode<T>>(&*arena::arena_value(self.id, Location::caller()))
            .sources
            .borrow()
            .newest_stamp()
    }

    /// How many times its function has run.
    #[track_caller]
    #[must_use]
    pub fn runs(self) -> u64 {
        arena::arena_value_as::<DerivedNode<T>>(&*arena::arena_value(self.id, Location::caller()))
            .runs
            .get()
    }
}

impl<T: PartialEq + 'static> Readable<T> for Derived<T> {
    #[track_caller]
    fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        let read_at = Location::caller();
        let node = arena::arena_value(self.id, read_at);
        let derived = arena::arena_value_as::<DerivedNode<T>>(&*node);
        derived.bring_up_to_date(Some(read_at));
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
