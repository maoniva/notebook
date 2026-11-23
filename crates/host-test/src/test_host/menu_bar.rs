use host_contract::{App, EventOutcome, HostEventKind, MenuBarMenu};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// The menus the app last put in the menu bar, empty before it put any.
    #[must_use]
    pub fn menu_bar(&self) -> &[MenuBarMenu] {
        &self.menu_bar
    }

    /// Chooses the item of the menu bar that reads `label`, as the person does with the pointer or its key, and
    /// gives what the app answered, or `None` when no item reads it.
    pub fn choose_menu_bar_item(&mut self, label: &str) -> Option<EventOutcome> {
        let action = self
            .menu_bar
            .iter()
            .flat_map(|menu| &menu.items)
            .find(|item| item.label == label)?
            .action
            .clone();
        Some(self.deliver(HostEventKind::MenuBarItemChosen { action }))
    }
}
