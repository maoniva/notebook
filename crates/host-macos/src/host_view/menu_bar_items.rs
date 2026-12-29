use std::ffi::CString;

use objc2::DefinedClass;
use objc2::runtime::Sel;
use objc2_app_kit::NSMenuItem;

use super::HostContentView;
use crate::alert_buttons::field_editing_selector;
use crate::key_presses::modifiers_of_flags;
use crate::menu_bar::action_of;

impl HostContentView {
    pub(super) fn choose_menu_bar_item(&self, item: &NSMenuItem) {
        if self.has_open_alert() {
            if let Some(selector) = field_editing_selector_of(item) {
                self.edit_open_alert_s_field(selector);
            }
            return;
        }
        if let Some(action) = action_of(item) {
            self.with_host(|host, now| host.choose_menu_bar_item(action, now));
        }
    }

    pub(super) fn menu_bar_item_is_enabled(&self, item: &NSMenuItem) -> bool {
        if self.has_open_alert() {
            return self.open_alert_has_field() && field_editing_selector_of(item).is_some();
        }
        let Some(action) = action_of(item) else {
            return true;
        };
        self.ivars()
            .running
            .try_borrow_mut()
            .ok()
            .and_then(|mut running| Some(running.host.as_mut()?.menu_bar_item_is_enabled(&action)))
            .unwrap_or(true)
    }
}

fn field_editing_selector_of(item: &NSMenuItem) -> Option<Sel> {
    let modifiers = modifiers_of_flags(item.keyEquivalentModifierMask().bits());
    let name = field_editing_selector(&item.keyEquivalent().to_string(), modifiers)?;
    Some(Sel::register(&CString::new(name).ok()?))
}
