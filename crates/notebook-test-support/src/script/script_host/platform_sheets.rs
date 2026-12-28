use host_contract::EventOutcome;
use host_test::{KeyboardOverSheet, TestHost};
use notebook_app::NotebookApp;

/// The part of a [`ScriptHost`](super::ScriptHost) that shows platform sheets. A host that shows none, such as a driven
/// window, keeps every answer as it is here.
pub trait PlatformSheetsHost {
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

impl PlatformSheetsHost for TestHost<NotebookApp> {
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
