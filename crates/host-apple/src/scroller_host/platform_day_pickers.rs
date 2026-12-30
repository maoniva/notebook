use host_contract::{
    App, DaysSinceEpoch, HostEventKind, HostTime, PlatformDayPicker, ServiceFailure, ServiceResult,
};

use super::ScrollerHost;

/// What the app's last calls left the caller to do about the platform's day pickers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayPickersToFollow {
    /// Whether to close the open day picker, which the app closed, and then to call
    /// [`ScrollerHost::day_picker_closed`].
    pub closes_open: bool,
    /// Whether to open the next one with [`ScrollerHost::take_day_picker_to_open`], from a turn of the main loop in
    /// which the caller holds nothing of the app's.
    pub opens_next: bool,
}

impl<A: App> ScrollerHost<A> {
    /// What is left to do about the day pickers since the last call, taken as [`Self::take_alerts_to_follow`] is.
    pub fn take_day_pickers_to_follow(&mut self) -> DayPickersToFollow {
        DayPickersToFollow {
            closes_open: self.platform.day_pickers.take_open_to_close(),
            opens_next: self.wants_day_picker_opened(),
        }
    }

    fn wants_day_picker_opened(&self) -> bool {
        self.platform.day_pickers.next_to_open().is_some()
            && !self.platform.menus.waits_or_is_open()
            && !self.platform.alerts.shown.waits_or_is_open()
            && !self.wants_text_input_followed()
            && !self.sheet.has_change()
    }

    /// Takes the next day picker, which the caller opens at once, and calls [`Self::day_picker_closed`] once it closed.
    /// It is `None` by the rules of [`Self::take_alert_to_open`], and while an alert waits, which opens before a day
    /// picker whichever the app asked for first.
    pub fn take_day_picker_to_open(&mut self, now: HostTime) -> Option<PlatformDayPicker> {
        if !self.wants_day_picker_opened() {
            return None;
        }
        let picker = self.platform.day_pickers.open_next()?;
        self.cancel_presses_that_are_down(now);
        if self.platform.day_pickers.take_open_to_close() {
            self.day_picker_closed(None, now);
            return None;
        }
        Some(picker)
    }

    /// Tells the app the open day picker closed, with the day it showed when the person pressed Done, or `None`. The
    /// app is given no day once it closed the picker itself, also when Done was pressed just before. A day picker is
    /// answered once: with none open this does nothing.
    pub fn day_picker_closed(&mut self, day: Option<DaysSinceEpoch>, now: HostTime) {
        let day = day.filter(|_| !self.platform.day_pickers.app_asked_to_close_open());
        self.answer_open_day_picker(ServiceResult::DayPicked(day), now);
    }

    /// Tells the app the platform could not show the day picker [`Self::take_day_picker_to_open`] gave.
    pub fn day_picker_not_shown(&mut self, now: HostTime) {
        self.answer_open_day_picker(ServiceResult::Failed(ServiceFailure::Unavailable), now);
    }

    fn answer_open_day_picker(&mut self, result: ServiceResult, now: HostTime) {
        if let Some(id) = self.platform.day_pickers.take_closed() {
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
