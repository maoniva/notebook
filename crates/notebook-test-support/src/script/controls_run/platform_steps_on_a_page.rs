use host_contract::{AppArea, EventOutcome, TextCommand};

use super::{ControlsRun, not_on_a_page};
use crate::script::toolbar_steps::ToolbarStep;

impl ControlsRun {
    pub(super) fn take_platform_step(&mut self, step: &ToolbarStep) -> Result<(), String> {
        let area = self.host.state().area;
        let outcome = if let Some((covered, keyboard)) = step.covered_and_keyboard_after(&area) {
            self.set_app_area(AppArea {
                covered,
                keyboard,
                ..area
            })
        } else if *step == ToolbarStep::PlatformSendsSelectAll {
            self.host.send_text_command(TextCommand::SelectAll)
        } else {
            return Err(not_on_a_page());
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    pub(super) fn set_app_area(&mut self, area: AppArea) -> EventOutcome {
        let mut state = self.host.state().clone();
        state.area = area;
        self.host.set_state(state)
    }
}
