use host_contract::TextCommand;

use super::{ControlsRun, not_on_a_page};
use crate::script::toolbar_steps::ToolbarStep;

impl ControlsRun {
    pub(super) fn take_platform_step(&mut self, step: &ToolbarStep) -> Result<(), String> {
        let mut state = self.host.state().clone();
        let outcome = if let Some(area) = step.area_covered(&state.area) {
            state.area = area;
            self.host.set_state(state)
        } else if *step == ToolbarStep::PlatformSendsSelectAll {
            self.host.send_text_command(TextCommand::SelectAll)
        } else {
            return Err(not_on_a_page());
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }
}
