use std::cell::Cell;
use std::panic::Location;
use std::rc::Rc;

use crate::arena::{self, ArenaValue};
use crate::derived::Derived;
use crate::graph;

/// The reactive values and worker values that some derived values were last worked out from.
///
/// They are found through however many derived values lie between, so that whether any changed is told without visiting
/// a derived value. The interface kit gathers what a branch of the view tree reads, to leave the branch out of a frame
/// in which none of it changed. It holds good until one of its values changes: the derived values may read others from
/// then on.
pub struct GatheredReads {
    number: u64,
    values: Vec<Rc<dyn ArenaValue>>,
}

thread_local! {
    static LAST_NUMBER: Cell<u64> = const { Cell::new(0) };
}

/// The number of the gathering that last reached a value, kept by each value, so that a gathering takes it in once
/// without comparing it with the others. A value reached by two gatherings in turns may be taken in again.
#[derive(Default)]
pub struct LastGathering(Cell<u64>);

impl LastGathering {
    /// Marks the value as reached by `gathered`, and answers whether that is the first time.
    pub const fn mark_reached_by(&self, gathered: &GatheredReads) -> bool {
        self.0.replace(gathered.number) != gathered.number
    }
}

impl Default for GatheredReads {
    fn default() -> Self {
        Self::with_room_for(0)
    }
}

impl std::fmt::Debug for GatheredReads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("GatheredReads")
            .field(&self.values.len())
            .finish()
    }
}

impl GatheredReads {
    /// No reads yet, with room for as many as `last` holds, for gathering the same branch again.
    #[must_use]
    pub fn with_room_of(last: &Self) -> Self {
        Self::with_room_for(last.values.len())
    }

    fn with_room_for(values: usize) -> Self {
        let number = LAST_NUMBER.get() + 1;
        LAST_NUMBER.set(number);
        Self {
            number,
            values: Vec::with_capacity(values),
        }
    }

    /// Adds what `derived` read when it last ran, but for what was gathered already.
    #[track_caller]
    pub fn gather<T: PartialEq + 'static>(&mut self, derived: Derived<T>) {
        arena::arena_value(derived.id(), Location::caller()).gather_written_reads(self);
    }

    pub(crate) fn push(&mut self, value: Rc<dyn ArenaValue>) {
        self.values.push(value);
    }

    /// The newest stamp among the values, or that of the thread's last drop of a scope that held values, if newer,
    /// since a value between may have been dropped.
    #[must_use]
    pub fn newest_stamp(&self) -> u64 {
        self.values
            .iter()
            .map(|value| value.changed_at())
            .fold(graph::last_drop_stamp(), u64::max)
    }
}
