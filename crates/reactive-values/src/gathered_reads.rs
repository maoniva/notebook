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
#[derive(Default)]
pub struct GatheredReads(Vec<Rc<dyn ArenaValue>>);

impl std::fmt::Debug for GatheredReads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("GatheredReads").field(&self.0.len()).finish()
    }
}

impl GatheredReads {
    /// No reads yet, with room for as many as `last` holds, for gathering the same branch again.
    #[must_use]
    pub fn with_room_of(last: &Self) -> Self {
        Self(Vec::with_capacity(last.0.len()))
    }

    /// Adds what `derived` read when it last ran.
    #[track_caller]
    pub fn gather<T: PartialEq + 'static>(&mut self, derived: Derived<T>) {
        arena::arena_value(derived.id(), Location::caller()).gather_written_reads(&mut self.0);
    }

    /// Keeps each value gathered once.
    pub fn drop_repeats(&mut self) {
        self.0
            .sort_unstable_by_key(|value| Rc::as_ptr(value).addr());
        self.0.dedup_by(|one, other| Rc::ptr_eq(one, other));
    }

    /// The newest stamp among the values, or that of the thread's last drop of a scope that held values, if newer,
    /// since a value between may have been dropped.
    #[must_use]
    pub fn newest_stamp(&self) -> u64 {
        self.0
            .iter()
            .map(|value| value.changed_at())
            .fold(graph::last_drop_stamp(), u64::max)
    }
}
