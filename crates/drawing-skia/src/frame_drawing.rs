use drawing::DisplayList;
use geometry::Scale;
use skia_safe::Canvas;

use crate::display_list_drawing::{KeptForDrawing, draw_straight_through};
use crate::frame_layers::{FrameLayers, LayerDrawing, compose_frame};

/// Draws frames for one renderer, straight through or from kept images, with all it keeps between them.
#[derive(Debug, Default)]
pub struct FrameDrawing {
    kept_for_drawing: KeptForDrawing,
    frame_layers: FrameLayers,
    layer_drawing: LayerDrawing,
}

impl FrameDrawing {
    /// Draws with typefaces made by the platform's own font machinery, keeping nothing yet.
    #[cfg(feature = "metal-device")]
    pub fn of_the_platform() -> Self {
        Self {
            kept_for_drawing: KeptForDrawing::of_the_platform(),
            ..Self::default()
        }
    }

    pub const fn set_layer_drawing(&mut self, layer_drawing: LayerDrawing) {
        self.layer_drawing = layer_drawing;
    }

    pub const fn frame_layers(&self) -> &FrameLayers {
        &self.frame_layers
    }

    /// Draws `display_list` onto `canvas` at `scale`, as the renderer's switch says.
    pub fn draw(&mut self, canvas: &Canvas, display_list: &DisplayList, scale: Scale) {
        match self.layer_drawing {
            LayerDrawing::StraightThrough => {
                draw_straight_through(canvas, &mut self.kept_for_drawing, display_list, scale);
            }
            LayerDrawing::FromKeptImages => compose_frame(
                canvas,
                &mut self.kept_for_drawing,
                &mut self.frame_layers,
                display_list,
                scale,
            ),
        }
    }

    /// Draws `list` onto `canvas` at `scale` for a warm-up, whatever the renderer's switch says, leaving what is kept
    /// of the frames' layers as it was.
    #[cfg(any(feature = "vulkan", feature = "metal"))]
    pub fn warm_up_with(
        &mut self,
        canvas: &Canvas,
        list: &crate::warm_up::ListToWarmUpWith,
        scale: Scale,
    ) {
        use crate::warm_up::ListToWarmUpWith;
        match list {
            ListToWarmUpWith::StraightThrough(display_list) => {
                draw_straight_through(canvas, &mut self.kept_for_drawing, display_list, scale);
            }
            ListToWarmUpWith::FromKeptImages(display_list) => compose_frame(
                canvas,
                &mut self.kept_for_drawing,
                &mut FrameLayers::default(),
                display_list,
                scale,
            ),
        }
    }
}
