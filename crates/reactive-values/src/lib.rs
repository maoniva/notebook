//! The pull-only graph of the interface thread (`docs/design/components.md`, "Reactive values").
//!
//! Every value lives in the thread's arena and belongs to the scope that was current when it was made. A handle,
//! [`Reactive`] or [`Derived`], names a value: it is `Copy` and not `Send`, and keeps nothing alive. Dropping a
//! scope's [`ScopeOwner`] drops its values and every scope made inside it; a read of a dropped value panics, naming
//! the value, where it was made, where it was read and the scope. Values are made only during a set-up, the run of
//! [`scope`]'s function, and a value made by screen code holds only [`ValueData`].

mod arena;
mod check;
mod derived;
mod graph;
mod reactive;
mod read;
mod set_up;

pub use arena::{ScopeOwner, live_values, scope};
pub use check::{CheckSwitch, MissedRead, check_derived_values, set_check_switch};
pub use derived::{Derived, derived, derived_for_kit};
pub use graph::revision;
pub use reactive::{Reactive, ValueData};
pub use read::{Mapped, Readable};
