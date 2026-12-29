use host_contract::{EventOutcome, PlatformMenu};
use host_test::{KeyboardOverSheet, TestHost};
use notebook_app::NotebookApp;

/// The part of a [`ScriptHost`](super::ScriptHost) that shows menus and sheets of the platform's. A host that shows
/// none, such as a driven window, whose menus the kit draws, keeps every answer as it is here.
pub trait PlatformMenusAndSheetsHost {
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

    /// The person drags the platform sheet that shows down until it is gone.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no sheets.
    fn dismiss_sheet(&mut self) -> Result<EventOutcome, String> {
        Err("this host shows no sheet of the platform's to dismiss".to_owned())
    }

    /// Raises `keyboard` over the platform sheet that shows, changes it, or takes it away.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no sheets.
    fn set_keyboard_over_sheet(
        &mut self,
        keyboard: Option<KeyboardOverSheet>,
    ) -> Result<EventOutcome, String> {
        let _ = keyboard;
        Err("this host shows no sheet of the platform's for a keyboard to cover".to_owned())
    }
}

impl PlatformMenusAndSheetsHost for TestHost<NotebookApp> {
    fn platform_menu(&self) -> Option<&PlatformMenu> {
        Self::platform_menu(self)
    }

    fn choose_platform_menu_item(&mut self, place: usize) -> Result<EventOutcome, String> {
        Ok(Self::choose_platform_menu_item(self, place))
    }

    fn dismiss_sheet(&mut self) -> Result<EventOutcome, String> {
        Ok(Self::dismiss_sheet(self))
    }

    fn set_keyboard_over_sheet(
        &mut self,
        keyboard: Option<KeyboardOverSheet>,
    ) -> Result<EventOutcome, String> {
        Ok(Self::set_keyboard_over_sheet(self, keyboard))
    }
}
