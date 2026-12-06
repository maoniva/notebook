use std::cell::Cell;

use crate::arena::live_arena_values;

/// Whether [`check_derived_values`] works out again every derived value that is up to date, to catch a read that
/// went untracked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckSwitch {
    /// [`check_derived_values`] does nothing.
    #[default]
    Off,
    /// Every derived value that is up to date is worked out again and compared with its kept result.
    On,
}

thread_local! {
    static CHECK_SWITCH: Cell<CheckSwitch> = const { Cell::new(CheckSwitch::Off) };
}

/// Sets the check switch of this thread's graph.
pub fn set_check_switch(switch: CheckSwitch) {
    CHECK_SWITCH.set(switch);
}

/// Whether the check switch of this thread's graph is on.
#[must_use]
pub fn check_switch() -> CheckSwitch {
    CHECK_SWITCH.get()
}

/// A derived value whose kept result differs from working it out again: one of its reads went untracked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissedRead {
    /// The derived value's name.
    pub name: &'static str,
}

impl std::fmt::Display for MissedRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the derived value `{}` kept a result that differs from working it out again: a read went untracked",
            self.name
        )
    }
}

impl std::error::Error for MissedRead {}

/// With the check switch on, works out again every derived value that is up to date and gives the first whose result
/// differs from the kept one. With it off, does nothing.
///
/// # Errors
///
/// The first derived value whose kept result differs from working it out again.
pub fn check_derived_values() -> Result<(), MissedRead> {
    if CHECK_SWITCH.get() == CheckSwitch::Off {
        return Ok(());
    }
    live_arena_values()
        .iter()
        .find_map(|node| node.differs_when_worked_out_again())
        .map_or(Ok(()), |name| Err(MissedRead { name }))
}
