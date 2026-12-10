/// Where a script's instruction count starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountingStart {
    /// At the launch: the app made and its host opened, and every step after.
    Launch,
    /// At the step `count instructions from here`, if the script has one.
    Step,
}

impl CountingStart {
    /// Runs `launch`, counted when the count starts at the launch.
    pub fn launch<T>(self, launch: impl FnOnce() -> T) -> T {
        match self {
            Self::Launch => counted_step(launch),
            Self::Step => launch(),
        }
    }
}

/// Runs `work`, a step of a script that counts instructions, so that an instruction count holds what every thread
/// does for the step and none of the run around it, such as the library made before the launch or the checks of an
/// `expect` step.
///
/// `cargo xtask instruction-counts` has Callgrind write what every thread did so far as this function starts, and
/// again as [`counted_work`] ends: the second of the two holds the step alone. Callgrind takes one such trigger on a
/// function, so the two are two functions, and neither is inlined.
#[inline(never)]
pub fn counted_step<T>(work: impl FnOnce() -> T) -> T {
    counted_work(work)
}

#[inline(never)]
fn counted_work<T>(work: impl FnOnce() -> T) -> T {
    work()
}
