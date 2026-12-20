use objc2::DefinedClass;
use objc2_app_kit::NSMenuItem;

use super::HostContentView;
use crate::menu_bar::action_of;

impl HostContentView {
    pub(super) fn choose_menu_bar_item(&self, item: &NSMenuItem) {
        if let Some(action) = action_of(item) {
            self.with_host(|host, now| host.choose_menu_bar_item(action, now));
        }
    }

    pub(super) fn menu_bar_item_is_enabled(&self, item: &NSMenuItem) -> bool {
        let Some(action) = action_of(item) else {
            return true;
        };
        self.ivars()
            .running
            .try_borrow_mut()
            .ok()
            .and_then(|mut running| Some(running.host.as_mut()?.menu_bar_item_is_enabled(&action)))
            .unwrap_or(false)
    }
}
