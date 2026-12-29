use crate::script::day_picker_steps::{DayPickerStep, check_day_picker};

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn take_day_picker_step(&mut self, step: &DayPickerStep) -> Result<(), String> {
        let open = self.host.platform_day_picker();
        let expected = match step {
            DayPickerStep::ExpectOpen(expected) => Some(expected),
            DayPickerStep::ExpectNone => None,
            _ if open.is_none() => {
                return Err(
                    "expected a day picker for the person to use, but the host shows none"
                        .to_owned(),
                );
            }
            DayPickerStep::Picks(day) => return self.host.pick_platform_day(*day),
            DayPickerStep::PressesDone => {
                self.last_outcome = Some(self.host.press_done_in_platform_day_picker()?);
                return Ok(());
            }
            DayPickerStep::GivesUp => {
                self.last_outcome = Some(self.host.give_up_platform_day_picker()?);
                return Ok(());
            }
        };
        check_day_picker(expected, open)
    }
}
