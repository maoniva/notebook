use crate::script::sheet_steps::{SheetStep, check_a_sheet_shows, check_sheet};

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn take_sheet_step(&mut self, step: SheetStep) -> Result<(), String> {
        let outcome = match step {
            SheetStep::PersonDismisses => {
                check_a_sheet_shows(self.host.state())?;
                self.host.dismiss_sheet()?
            }
            SheetStep::Keyboard(keyboard) => {
                check_a_sheet_shows(self.host.state())?;
                self.host.set_keyboard_over_sheet(keyboard)?
            }
            SheetStep::Expect(expected) => {
                return check_sheet(expected, self.host.state(), self.host.last_frame());
            }
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }
}
