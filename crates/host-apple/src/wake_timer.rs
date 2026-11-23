use std::time::Duration;

use host_contract::HostTime;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::sel;
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};

/// A timer on the main run loop for the time the app last asked to be woken at (`HostRequest::WakeAt`).
///
/// It fires once, at or after that time, by calling the host view's `wakeTimerFired:`; the view then wakes the app
/// with `ScrollerHost::wake_if_due`. It fires during a live scroll too.
#[derive(Debug, Default)]
pub struct WakeTimer {
    timer: Option<(HostTime, Retained<NSTimer>)>,
}

impl WakeTimer {
    /// Sets the timer to fire at `wake_at`, `now` being the host's time, calling `wakeTimerFired:` on `target`, or
    /// stops it when the app waits for no time. A timer already set for that time is left as it is.
    ///
    /// # Safety
    ///
    /// `target` must answer `wakeTimerFired:` with one argument, the timer, on the main thread.
    pub unsafe fn set(&mut self, wake_at: Option<HostTime>, now: HostTime, target: &AnyObject) {
        if self.timer.as_ref().map(|(at, _)| *at) == wake_at {
            return;
        }
        if let Some((_, timer)) = self.timer.take() {
            timer.invalidate();
        }
        let Some(wake_at) = wake_at else {
            return;
        };
        let interval = wake_at
            .0
            .saturating_sub(now.0)
            .max(Duration::from_millis(1));
        // SAFETY: the timer is made with an interval, a target that the caller promises answers the selector with a timer
        // argument and that the timer holds until it fires or is invalidated, no user info and no repeating.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                interval.as_secs_f64(),
                target,
                sel!(wakeTimerFired:),
                None,
                false,
            )
        };
        // SAFETY: `NSRunLoopCommonModes` is a constant Foundation defines before any code runs and never frees, and
        // the timer is a valid, retained `NSTimer` that the run loop retains in turn.
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.timer = Some((wake_at, timer));
    }

    /// Forgets the timer, which has fired.
    pub fn fired(&mut self) {
        self.timer = None;
    }
}
