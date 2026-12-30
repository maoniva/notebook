use host_contract::{App, EditMenu, EventOutcome, HostEventKind, TextLookUp};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// How many times the app asked to show the platform's edit menu.
    pub const fn edit_menus_shown(&self) -> usize {
        self.edit_menus_shown
    }

    /// Tells the app the platform would show its own edit menu now, after a short tap that left the selection as it
    /// was when `after_tap_in_place`.
    pub fn send_edit_menu_wanted(&mut self, after_tap_in_place: bool) -> EventOutcome {
        self.deliver(HostEventKind::EditMenuWanted { after_tap_in_place })
    }

    pub(super) fn show_edit_menu(&mut self) {
        assert!(
            matches!(self.state.abilities.edit_menu, EditMenu::OnRequest(_)),
            "the app asked for the platform's edit menu of a host that has none"
        );
        self.edit_menus_shown += 1;
    }

    pub(super) fn check_text_can_be_looked_up(&self) {
        assert_eq!(
            self.state.abilities.text_look_up,
            TextLookUp::Panel,
            "the app asked to look up text of a host that cannot"
        );
    }
}
