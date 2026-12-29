use host_apple::{AlertsToFollow, MenusToFollow, ScrollerHost};
use host_contract::App;

/// What the app's last calls left the macOS host to do about the platform's menus and alerts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenusAndAlertsToFollow {
    /// What is left to do about the menus.
    pub menus: MenusToFollow,
    /// What is left to do about the alerts.
    pub alerts: AlertsToFollow,
}

impl MenusAndAlertsToFollow {
    /// Takes what is left to do from `host`, whose requests of text input the caller took first. A sheet the app asked
    /// for is dropped, since the Mac shows none, so that no alert waits for it.
    pub fn of<A: App>(host: &mut ScrollerHost<A>) -> Self {
        let _not_shown_on_the_mac = host.take_sheet_change();
        Self {
            menus: host.take_menus_to_follow(),
            alerts: host.take_alerts_to_follow(),
        }
    }
}
