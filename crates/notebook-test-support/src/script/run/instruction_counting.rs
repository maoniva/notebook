use std::thread;
use std::time::Duration;

use reactive_values::CheckSwitch;

const THE_SETUP_IS_DONE_WITHIN: Duration = Duration::from_secs(1);
const OTHER_THREADS_FINISH_WITHIN: Duration = Duration::from_millis(100);

/// Waits, asleep, for what the steps before the count left other threads to do, such as closing the library of an
/// earlier launch, so that none of it is counted.
pub fn let_the_setup_finish() {
    thread::sleep(THE_SETUP_IS_DONE_WITHIN);
}

/// Where a script's instruction count starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountingStart {
    /// At the launch: the app made and its host opened, and every step after.
    Launch,
    /// At the step `count instructions from here`.
    Step,
    /// Nowhere: the script counts nothing.
    Never,
}

impl CountingStart {
    /// The check switch of a run: off in one that counts, since the app that ships never works its derived values out
    /// again to check them.
    pub const fn check_switch(self) -> CheckSwitch {
        match self {
            Self::Launch | Self::Step => CheckSwitch::Off,
            Self::Never => CheckSwitch::On,
        }
    }

    /// Runs `launch`, counted when the count starts at the launch.
    pub fn launch<T>(self, launch: impl FnOnce() -> T) -> T {
        match self {
            Self::Launch => {
                let_the_setup_finish();
                counted_step(launch)
            }
            Self::Step | Self::Never => launch(),
        }
    }
}

/// Runs `work`, a step of a script that counts instructions, so that an instruction count holds what every thread
/// does for the step and none of the run around it, such as the library made before the launch or the checks of an
/// `expect` step.
///
/// The storage thread goes on once it has answered, merging the search index after a save, so the step waits, asleep,
/// for what it started to be done. Without that the merge fell in the count or after it by how the threads took
/// turns, which put the same save 1.4% apart between two of GitHub's runners (#981).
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
    let done = work();
    thread::sleep(OTHER_THREADS_FINISH_WITHIN);
    done
}
