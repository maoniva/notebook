use std::cell::Cell;
use std::rc::Rc;

use host_contract::HostTime;
use notebook_model::Time;

use crate::script::saving_steps::WallClockStep;

/// The wall clock of a script's device: it runs with the host's clock from the script's launch time, over every
/// launch of the script, but for what the script's steps move it by.
#[derive(Clone, Debug)]
pub(super) struct ScriptWallClock {
    at_host_time_zero: Rc<Cell<Time>>,
}

impl ScriptWallClock {
    pub(super) fn running_from(launched_at: Time) -> Self {
        Self {
            at_host_time_zero: Rc::new(Cell::new(launched_at)),
        }
    }

    pub(super) fn reader(&self) -> impl Fn(HostTime) -> Time + 'static {
        let at_host_time_zero = Rc::clone(&self.at_host_time_zero);
        move |time| at_host_time_zero.get().after(time.0)
    }

    pub(super) fn take(&self, step: WallClockStep) {
        let before = self.at_host_time_zero.get();
        self.at_host_time_zero.set(match step {
            WallClockStep::RunsOnAsleep(slept) => before.after(slept),
            WallClockStep::IsSetBack(by) => Time::from_unix_millis(
                before.unix_millis() - i64::try_from(by.as_millis()).unwrap_or(i64::MAX),
            ),
        });
    }
}
