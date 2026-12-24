use host_contract::{AppArea, EventOutcome, TextCommand};

use super::{ControlsRun, not_on_a_page};
use crate::script::toolbar_steps::{ToolbarStep, keyboard_place};

impl ControlsRun {
    pub(super) fn take_platform_step(&mut self, step: &ToolbarStep) -> Result<(), String> {
        let area = self.host.state().area;
        let outcome = match *step {
            ToolbarStep::Covered(covered) => self.set_app_area(AppArea { covered, ..area }),
            ToolbarStep::Keyboard(height) => {
                let keyboard = height.map(|height| keyboard_place(area.size, height));
                self.set_app_area(AppArea { keyboard, ..area })
            }
            ToolbarStep::PlatformSendsSelectAll => {
                self.host.send_text_command(TextCommand::SelectAll)
            }
            _ => return Err(not_on_a_page()),
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    fn set_app_area(&mut self, area: AppArea) -> EventOutcome {
        let mut state = self.host.state().clone();
        state.area = area;
        self.host.set_state(state)
    }
}
