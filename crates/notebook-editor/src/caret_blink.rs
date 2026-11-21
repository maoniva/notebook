use std::time::Duration;

use host_contract::HostTime;

/// When a blinking caret is shown, and when it next changes.
///
/// The caret is shown from the moment it was last placed or the window last gained focus, for one interval, then
/// hidden for one, and so on. It does not blink when the platform says it does not blink: then it is always shown.
/// Whether the window has the keyboard's focus is the interface model's, and the caret is drawn only while it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaretBlink {
    interval: Option<Duration>,
    shown_from: HostTime,
}

impl CaretBlink {
    /// A caret that stays on and off for `interval` each, or never blinks when it is `None`, shown from time zero.
    #[must_use]
    pub const fn new(interval: Option<Duration>) -> Self {
        Self {
            interval,
            shown_from: HostTime(Duration::ZERO),
        }
    }

    /// Changes how long the caret stays on and off, keeping when it was shown from.
    pub const fn set_interval(&mut self, interval: Option<Duration>) {
        self.interval = interval;
    }

    /// Shows the caret from `now` on, as when it is placed or the window gains focus.
    pub const fn restart(&mut self, now: HostTime) {
        self.shown_from = now;
    }

    /// Whether the caret is shown at `time`.
    #[must_use]
    pub fn is_shown(&self, time: HostTime) -> bool {
        self.blinking_interval().is_none_or(|interval| {
            intervals_since(self.shown_from, time, interval).is_multiple_of(2)
        })
    }

    /// The next time after `time` at which the caret is shown or hidden, or `None` while it does not blink.
    #[must_use]
    pub fn next_change(&self, time: HostTime) -> Option<HostTime> {
        let interval = self.blinking_interval()?;
        let passed = intervals_since(self.shown_from, time, interval);
        let next = u32::try_from(passed + 1).unwrap_or(u32::MAX);
        Some(HostTime(self.shown_from.0 + interval * next))
    }

    fn blinking_interval(&self) -> Option<Duration> {
        self.interval.filter(|interval| !interval.is_zero())
    }
}

const fn intervals_since(start: HostTime, time: HostTime, interval: Duration) -> u128 {
    time.0.saturating_sub(start.0).as_nanos() / interval.as_nanos()
}
