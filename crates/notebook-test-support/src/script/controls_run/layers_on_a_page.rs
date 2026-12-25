use super::ControlsRun;

impl ControlsRun {
    pub(super) fn check_layers_if_drawn(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.frame_drawn_unchecked) {
            return Ok(());
        }
        let app = self.host.app();
        self.layer_checks
            .check_while_switched_on(self.host.last_frame(), &|key| app.name_of_layer(key))
    }
}
