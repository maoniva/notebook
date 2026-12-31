//! The pull-only graph of the interface thread (`docs/design/components.md`, "Reactive values").
//!
//! Every value lives in the thread's arena and belongs to the scope that was current when it was made. A handle,
//! [`Reactive`], [`Derived`] or [`Worker`], names a value: it is `Copy` and not `Send`, and keeps nothing alive. Dropping a
//! scope's [`ScopeOwner`] drops its values and every scope made inside it; a read of a dropped value panics, naming
//! the value, where it was made, where it was read and the scope. Values are made only during a set-up, the run of
//! [`scope`]'s function, and a value made by screen code holds only [`ValueData`].
//!
//! A [`Worker`] value is worked out off the interface thread: each change of its inputs sends a numbered request to
//! the work, whose answer comes back with the wake given to [`set_interface_thread_wake`] and is written by
//! [`take_in_answers`]. In a debug build a derived value whose own run is longer than the time limit, by the clock
//! a host offers with [`offer_time_limit_clock`], the time a thread itself has worked, panics naming it.

mod arena;
mod check;
mod derived;
mod gathered_reads;
mod graph;
mod reactive;
mod read;
mod set_up;
mod worker;

pub use arena::{
    ScopeId, ScopeOwner, current_scope_id, derived_value_runs, live_values, scope,
    set_up_in_scope_for_kit,
};
pub use check::{CheckSwitch, MissedRead, check_derived_values, check_switch, set_check_switch};
pub use derived::{Derived, derived, derived_for_kit};
pub use gathered_reads::GatheredReads;
pub use graph::{offer_time_limit_clock, revision, set_time_limit_clock};
pub use reactive::{Reactive, ValueData};
pub use read::{Mapped, Readable};
pub use worker::{
    StopFlag, WorkRequest, Worker, WorkerState, run_waiting_jobs, set_interface_thread_wake, take_in_answers, worker,
    worker_on,
};
