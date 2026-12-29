use objc2::DefinedClass;
use objc2_app_kit::NSMenuItem;

use super::HostContentView;
use crate::field_editing::FieldEditing;
use crate::key_presses::modifiers_of_flags;
use crate::menu_bar::action_of;

impl HostContentView {
    pub(super) fn choose_menu_bar_item(&self, item: &NSMenuItem) {
        if self.has_open_alert() {
            if let Some(editing) = field_editing_of(item) {
                self.edit_field_of_open_alert(editing);
            }
            return;
        }
        if let Some(action) = action_of(item) {
            self.with_host(|host, now| host.choose_menu_bar_item(action, now));
        }
    }

    pub(super) fn menu_bar_item_is_enabled(&self, item: &NSMenuItem) -> bool {
        if self.has_open_alert() {
            return self.open_alert_has_field() && field_editing_of(item).is_some();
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

fn field_editing_of(item: &NSMenuItem) -> Option<FieldEditing> {
    let modifiers = modifiers_of_flags(item.keyEquivalentModifierMask().bits());
    FieldEditing::of_key(&item.keyEquivalent().to_string(), modifiers)
}
