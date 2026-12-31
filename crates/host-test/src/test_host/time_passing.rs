use std::time::Duration;

use host_contract::{App, HostEventKind, HostTime};

use super::TestHost;

const WAKES_AT_ONE_TIME_LIMIT: usize = 100;

impl<A: App> TestHost<A> {
    /// Moves the clock on by `duration`, delivering a [`HostEventKind::Wake`] at each time the app asked for on the
    /// way, the last one included.
    ///
    /// # Panics
    ///
    /// Panics if the app asks to be woken at one time again and again, which would never let the clock move.
    pub fn advance_time(&mut self, duration: Duration) {
        let target = HostTime(self.time.0 + duration);
        if let Some(lifts_at) = self.held_row_lifts_at().filter(|time| *time <= target) {
            self.wake_until(lifts_at);
            self.lift_held_row();
        }
        if let Some(begins_at) = self
            .platform_hold_begins_at()
            .filter(|time| *time <= target)
        {
            self.wake_until(begins_at);
            self.begin_platform_hold();
        }
        self.wake_until(target);
        self.cancel_platform_gestures_the_app_beat();
    }

    fn wake_until(&mut self, target: HostTime) {
        let mut wakes_at_one_time = 0;
        while let Some(wake_at) = self.wake_at.filter(|wake_at| *wake_at <= target) {
            self.wake_at = None;
            if wake_at > self.time {
                self.time = wake_at;
                wakes_at_one_time = 0;
            }
            wakes_at_one_time += 1;
            assert!(
                wakes_at_one_time <= WAKES_AT_ONE_TIME_LIMIT,
                "the app asked to be woken at {:?} more than {WAKES_AT_ONE_TIME_LIMIT} times",
                self.time
            );
            self.deliver(HostEventKind::Wake);
        }
        self.time = target;
    }
}
