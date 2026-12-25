use drawing::DisplayList;
use geometry::Scale;
use skia_safe::Canvas;

use crate::display_list_drawing::{KeptForDrawing, draw_straight_through};
use crate::frame_layers::{FrameLayers, LayerGroupDrawing, compose_frame};

/// Draws frames for one renderer, straight through or from kept images, with all it keeps between them.
#[derive(Debug, Default)]
pub struct FrameDrawing {
    kept_for_drawing: KeptForDrawing,
    frame_layers: FrameLayers,
    layer_group_drawing: LayerGroupDrawing,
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

    pub const fn set_layer_group_drawing(&mut self, layer_group_drawing: LayerGroupDrawing) {
        self.layer_group_drawing = layer_group_drawing;
    }

    pub const fn frame_layers(&self) -> &FrameLayers {
        &self.frame_layers
    }

    /// Draws `display_list` onto `canvas` at `scale`, as the renderer's switch says.
    pub fn draw(&mut self, canvas: &Canvas, display_list: &DisplayList, scale: Scale) {
        draw_with(
            canvas,
            &mut self.kept_for_drawing,
            &mut self.frame_layers,
            &ListToDraw {
                display_list,
                layer_group_drawing: self.layer_group_drawing,
            },
            scale,
        );
    }

    /// Draws `list` onto `canvas` at `scale` for a warm-up, as it says and whatever the renderer's switch says,
    /// leaving what is kept of the frames' layers as it was.
    #[cfg(any(feature = "vulkan", feature = "metal"))]
    pub fn warm_up_with(
        &mut self,
        canvas: &Canvas,
        list: &crate::warm_up::ListToWarmUpWith,
        scale: Scale,
    ) {
        draw_with(
            canvas,
            &mut self.kept_for_drawing,
            &mut FrameLayers::default(),
            &ListToDraw {
                display_list: &list.display_list,
                layer_group_drawing: list.layer_group_drawing,
            },
            scale,
        );
    }
}

struct ListToDraw<'a> {
    display_list: &'a DisplayList,
    layer_group_drawing: LayerGroupDrawing,
}

fn draw_with(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    frame_layers: &mut FrameLayers,
    list: &ListToDraw<'_>,
    scale: Scale,
) {
    let display_list = list.display_list;
    match list.layer_group_drawing {
        LayerGroupDrawing::StraightThrough => {
            draw_straight_through(canvas, kept_for_drawing, display_list, scale);
        }
        LayerGroupDrawing::FromKeptImages => {
            compose_frame(canvas, kept_for_drawing, frame_layers, display_list, scale);
        }
    }
}
