use host_contract::{
    DaysSinceEpoch, EventOutcome, InputSelection, PlatformAlert, PlatformDayPicker, PlatformMenu,
};
use host_test::{KeyboardOverSheet, TestHost};
use notebook_app::NotebookApp;

use crate::script::segmented_control_steps::{PlatformSegmentChoice, choose_platform_segment};

const NO_DAY_PICKER: &str = "this host shows no day picker of the platform's";

/// The part of a [`ScriptHost`](super::ScriptHost) that shows menus, alerts, day pickers, segmented controls and
/// sheets of the platform's.
///
/// A host that shows none, such as a driven window, whose menus and dialogs the kit draws, keeps every answer as it is
/// here.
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

    /// Chooses a segment in one of the platform's segmented controls the last frame lays.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that lays no segmented controls of the platform's.
    fn choose_platform_segment(
        &mut self,
        choice: &PlatformSegmentChoice,
    ) -> Result<EventOutcome, String> {
        Err(format!(
            "this host lays no segmented control of the platform's to choose \"{}\" in",
            choice.segment
        ))
    }

    /// The alert of the platform's that is open, or `None`.
    fn platform_alert(&self) -> Option<&PlatformAlert> {
        None
    }

    /// The selection of the open alert's field, or `None` when no alert with a field is open.
    fn platform_alert_field_selection(&self) -> Option<InputSelection> {
        None
    }

    /// Presses the button at `place` of the open alert.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no alerts of the platform's.
    fn press_platform_alert_button(&mut self, place: usize) -> Result<EventOutcome, String> {
        Err(format!(
            "this host shows no alert of the platform's to press button {place} of"
        ))
    }

    /// The day picker of the platform's that is open, or `None`.
    fn platform_day_picker(&self) -> Option<&PlatformDayPicker> {
        None
    }

    /// Picks `day` in the open day picker, which sets nothing yet.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no day pickers of the platform's.
    fn pick_platform_day(&mut self, day: DaysSinceEpoch) -> Result<(), String> {
        let _ = day;
        Err(NO_DAY_PICKER.to_owned())
    }

    /// Presses Done in the open day picker.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no day pickers of the platform's.
    fn press_done_in_platform_day_picker(&mut self) -> Result<EventOutcome, String> {
        Err(NO_DAY_PICKER.to_owned())
    }

    /// Closes the open day picker with no day set.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, such as one that shows no day pickers of the platform's.
    fn give_up_platform_day_picker(&mut self) -> Result<EventOutcome, String> {
        Err(NO_DAY_PICKER.to_owned())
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
    fn choose_platform_segment(
        &mut self,
        choice: &PlatformSegmentChoice,
    ) -> Result<EventOutcome, String> {
        choose_platform_segment(self, choice)
    }

    fn platform_menu(&self) -> Option<&PlatformMenu> {
        Self::platform_menu(self)
    }

    fn choose_platform_menu_item(&mut self, place: usize) -> Result<EventOutcome, String> {
        Ok(Self::choose_platform_menu_item(self, place))
    }

    fn platform_alert(&self) -> Option<&PlatformAlert> {
        Self::platform_alert(self)
    }

    fn platform_alert_field_selection(&self) -> Option<InputSelection> {
        Self::platform_alert_field_selection(self)
    }

    fn press_platform_alert_button(&mut self, place: usize) -> Result<EventOutcome, String> {
        Ok(Self::press_platform_alert_button(self, place))
    }

    fn platform_day_picker(&self) -> Option<&PlatformDayPicker> {
        Self::platform_day_picker(self)
    }

    fn pick_platform_day(&mut self, day: DaysSinceEpoch) -> Result<(), String> {
        Self::pick_platform_day(self, day);
        Ok(())
    }

    fn press_done_in_platform_day_picker(&mut self) -> Result<EventOutcome, String> {
        Ok(Self::press_done_in_platform_day_picker(self))
    }

    fn give_up_platform_day_picker(&mut self) -> Result<EventOutcome, String> {
        Ok(Self::give_up_platform_day_picker(self))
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
