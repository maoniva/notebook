use host_contract::{EventOutcome, PlatformMenu};
use host_test::TestHost;
use notebook_app::NotebookApp;

/// The part of a [`ScriptHost`](super::ScriptHost) that shows menus of the platform's. A host that shows none, such as a
/// driven window, whose menus the kit draws, keeps every answer as it is here.
pub trait PlatformMenusHost {
    /// The menu of the platform's that is open, or `None`.
    fn platform_menu(&self) -> Option<&PlatformMenu> {
        None
    }

    /// Chooses the item at `place` of the open menu, as [`PlatformMenu::items`] counts them.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no menus of the platform's.
    fn choose_platform_menu_item(&mut self, place: usize) -> Result<EventOutcome, String> {
        Err(format!(
            "this host shows no menu of the platform's to choose item {place} of"
        ))
    }
}

impl PlatformMenusHost for TestHost<NotebookApp> {
    fn platform_menu(&self) -> Option<&PlatformMenu> {
        Self::platform_menu(self)
    }

    fn choose_platform_menu_item(&mut self, place: usize) -> Result<EventOutcome, String> {
        Ok(Self::choose_platform_menu_item(self, place))
    }
}
