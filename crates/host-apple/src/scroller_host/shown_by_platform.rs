use host_contract::App;

use super::ScrollerHost;
use super::platform_alerts::AlertsToFollow;
use super::platform_day_pickers::DayPickersToFollow;
use super::platform_menus::MenusToFollow;

/// What the app's last calls left the caller to do about what the platform shows for the app in its own way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownByPlatformToFollow {
    /// What is left to do about the menus.
    pub menus: MenusToFollow,
    /// What is left to do about the alerts.
    pub alerts: AlertsToFollow,
    /// What is left to do about the day pickers.
    pub day_pickers: DayPickersToFollow,
}

impl<A: App> ScrollerHost<A> {
    /// What is left to do about the menus, the alerts and the day pickers since the last call, taken as
    /// [`Self::take_alerts_to_follow`] says.
    pub fn take_shown_by_platform_to_follow(&mut self) -> ShownByPlatformToFollow {
        ShownByPlatformToFollow {
            menus: self.take_menus_to_follow(),
            alerts: self.take_alerts_to_follow(),
            day_pickers: self.take_day_pickers_to_follow(),
        }
    }

    /// Whether a menu, an alert or a day picker waits to open or is open.
    pub fn has_shown_by_platform(&self) -> bool {
        self.platform.menus.waits_or_is_open()
            || self.platform.alerts.shown.waits_or_is_open()
            || self.platform.day_pickers.waits_or_is_open()
    }
}
