use drawing::DisplayList;
use host_contract::App;

use crate::FirstUse;

/// When a host warms its renderer up with the app's display lists (`App::warm_up_display_list`).
///
/// Once the first frame is presented, it takes one display list a step, in order, each step while the app is idle,
/// until the app has none left. Without this module a host warms up with nothing.
///
/// A step blocks the main thread while the renderer draws its view and the graphics card's driver compiles what it
/// needs: up to 124 ms for the first view on the Mac after an install, up to 419 ms for one view in the iOS simulator
/// after an install, nearly all of it one shadow, and up to 25 ms on Linux (`docs/speed-measurements.md`). Input
/// that arrives during a step waits for it to end, though not for the steps after it, since the host takes each in a
/// pass of its event loop of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarmUp {
    next: Option<usize>,
    first_frame_presented: bool,
}

impl WarmUp {
    /// The warm-up `first_use` asks for, or one that is already over when it asks for none.
    #[must_use]
    pub const fn new(first_use: &FirstUse) -> Self {
        Self {
            next: if first_use.warm_up { Some(0) } else { None },
            first_frame_presented: false,
        }
    }

    /// Notes that a frame was presented.
    pub const fn frame_presented(&mut self) {
        self.first_frame_presented = true;
    }

    /// The next display list to warm up with, from `app`, with its number, which the host calls while the app is
    /// idle, or `None` before the first frame is presented and once the app has none left, which ends the warm-up.
    pub fn next_display_list(&mut self, app: &mut impl App) -> Option<(usize, DisplayList)> {
        let number = self.next.filter(|_| self.first_frame_presented)?;
        let display_list = app.warm_up_display_list(number);
        self.next = display_list.as_ref().map(|_| number + 1);
        display_list.map(|display_list| (number, display_list))
    }

    /// Whether a step waits to be taken once the app is idle: the first frame was presented and the app may have
    /// more display lists, so that the host comes back for the next.
    #[must_use]
    pub const fn has_step_waiting(&self) -> bool {
        self.first_frame_presented && self.next.is_some()
    }

    /// Whether the host takes a step now, which it does only while the app is idle: a step waits, the app wants no
    /// frame or layout pass, and no wake the app asked for is due, each of which comes before the warm-up.
    #[must_use]
    pub const fn steps_now(&self, app: AppActivity) -> bool {
        self.has_step_waiting() && !app.frame_or_layout_wanted && !app.wake_due
    }
}

/// What the app waits for, as far as a host's warm-up goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppActivity {
    /// Whether the app wants a frame drawn, or a layout pass on a host that lays out apart from drawing.
    pub frame_or_layout_wanted: bool,
    /// Whether the time the app asked to be woken at has come and it is not woken yet. A host whose timers fire on
    /// their own between steps, as the macOS host's run loop timers do, never finds one due.
    pub wake_due: bool,
}
