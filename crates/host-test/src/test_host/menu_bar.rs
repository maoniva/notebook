use host_contract::{App, EventOutcome, HostEventKind, MenuBar};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// What the app last put in the menu bar, empty before it put anything there.
    #[must_use]
    pub const fn menu_bar(&self) -> &MenuBar {
        &self.menu_bar
    }

    /// Chooses the item of the menu bar that reads `label`, as the person does with the pointer or its key, and
    /// gives what the app answered, or `None` when no item reads it.
    pub fn choose_menu_bar_item(&mut self, label: &str) -> Option<EventOutcome> {
        let action = self
            .menu_bar
            .items()
            .find(|item| item.label == label)?
            .action
            .clone();
        Some(self.deliver(HostEventKind::MenuBarItemChosen { action }))
    }
}
