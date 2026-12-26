use geometry::Rect;

use super::ControlsRun;
use crate::script::frame_checks::check_layer_groups_covering;
use crate::script::kept_image_steps::{KeptImagesExpected, check_kept_images_drawn_or_let_go};

impl ControlsRun {
    pub(super) fn check_layers_if_drawn(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.frame_drawn_unchecked) {
            return Ok(());
        }
        let app = self.host.app();
        self.layer_checks
            .check_while_switched_on(self.host.last_frame(), &|key| app.name_of_layer(key))
    }

    pub(super) fn check_kept_images(&self, expected: &KeptImagesExpected) -> Result<(), String> {
        check_kept_images_drawn_or_let_go(Some(&self.layer_checks), expected)
    }

    pub(super) fn check_layer_groups(&self, expected: &[Rect]) -> Result<(), String> {
        check_layer_groups_covering(self.host.last_frame(), expected)
    }
}
