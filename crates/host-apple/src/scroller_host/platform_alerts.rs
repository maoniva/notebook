use host_contract::{
    AlertAnswer, AlertFieldCheck, App, HostEventKind, HostTime, PlatformAlert, RequestId,
    ServiceFailure, ServiceResult,
};

use super::ScrollerHost;
use super::platform_menus::MenusToFollow;
use super::shown_in_turn::ShownInTurn;

#[derive(Debug, Default)]
pub(super) struct PlatformAlerts {
    pub(super) shown: ShownInTurn<PlatformAlert>,
    field_check: Option<AlertFieldCheck>,
}

impl PlatformAlerts {
    pub(super) fn keep_field_check(&mut self, id: RequestId, check: AlertFieldCheck) {
        if self.shown.open() == Some(id) {
            self.field_check = Some(check);
        }
    }
}

/// What the app's last calls left the caller to do about the platform's alerts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertsToFollow {
    /// Whether to close the open alert, which the app closed, and then to call [`ScrollerHost::alert_closed`].
    pub closes_open: bool,
    /// Whether to open the next one with [`ScrollerHost::take_alert_to_open`], from a turn of the main loop in which the
    /// caller holds nothing of the app's.
    pub opens_next: bool,
}

/// What the app's last calls left the caller to do about the platform's menus and alerts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenusAndAlertsToFollow {
    /// What is left to do about the menus.
    pub menus: MenusToFollow,
    /// What is left to do about the alerts.
    pub alerts: AlertsToFollow,
}

impl<A: App> ScrollerHost<A> {
    /// What is left to do about the menus and the alerts since the last call, taken as
    /// [`Self::take_alerts_to_follow`] says.
    pub fn take_menus_and_alerts_to_follow(&mut self) -> MenusAndAlertsToFollow {
        MenusAndAlertsToFollow {
            menus: self.take_menus_to_follow(),
            alerts: self.take_alerts_to_follow(),
        }
    }

    /// What is left to do about the alerts since the last call. A caller that takes the requests of text input
    /// and the change of the sheet too takes those first, since no alert opens before them.
    pub fn take_alerts_to_follow(&mut self) -> AlertsToFollow {
        AlertsToFollow {
            closes_open: self.platform.alerts.shown.take_open_to_close(),
            opens_next: self.wants_alert_opened(),
        }
    }

    fn wants_alert_opened(&self) -> bool {
        self.platform.alerts.shown.next_to_open().is_some()
            && !self.platform.menus.waits_or_is_open()
            && !self.wants_text_input_followed()
            && !self.sheet.has_change()
    }

    /// Takes the next alert, which the caller opens at once, and calls [`Self::alert_closed`] once it closed. It is
    /// `None` when none waits, when a menu or another alert is open, and when a menu waits, which opens before an alert
    /// whichever the app asked for first. It is `None` too until the caller has taken the requests of text input, so
    /// that the platform keeps no focus of the app's text to give back after the alert, and the change of the sheet, so
    /// that no alert opens over a sheet that is about to close and goes with it unanswered.
    ///
    /// The presses that are down are cancelled. When the app closes the alert as they end, it is answered and `None`
    /// given, and one that waits behind it is left for another turn, which [`Self::take_alerts_to_follow`] asks for.
    pub fn take_alert_to_open(&mut self, now: HostTime) -> Option<PlatformAlert> {
        if !self.wants_alert_opened() {
            return None;
        }
        let alert = self.platform.alerts.shown.open_next()?;
        self.cancel_presses_that_are_down(now);
        if self.platform.alerts.shown.take_open_to_close() {
            self.alert_closed(AlertAnswer::default(), now);
            return None;
        }
        Some(alert)
    }

    /// Tells the app that the field of the open alert holds `text` now, and gives what the app says of it, for the
    /// alert to show. It is `None` when no alert is open.
    pub fn alert_text_changed(&mut self, text: String, now: HostTime) -> Option<AlertFieldCheck> {
        let alert = self.platform.alerts.shown.open()?;
        self.platform.alerts.field_check = None;
        self.deliver(now, HostEventKind::AlertTextChanged { alert, text });
        self.platform.alerts.field_check.take()
    }

    /// Tells the app how the open alert closed. An alert is answered once: with none open this does nothing.
    pub fn alert_closed(&mut self, answer: AlertAnswer, now: HostTime) {
        self.answer_open_alert(ServiceResult::AlertAnswered(answer), now);
    }

    /// Tells the app the platform could not show the alert [`Self::take_alert_to_open`] gave.
    pub fn alert_not_shown(&mut self, now: HostTime) {
        self.answer_open_alert(ServiceResult::Failed(ServiceFailure::Unavailable), now);
    }

    fn answer_open_alert(&mut self, result: ServiceResult, now: HostTime) {
        if let Some(id) = self.platform.alerts.shown.take_closed() {
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
