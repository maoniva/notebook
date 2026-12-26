#[cfg(any(
    feature = "vulkan",
    feature = "metal",
    feature = "graphite-vulkan",
    feature = "graphite-metal"
))]
use drawing::KeptImageCounts;
use drawing::{DisplayList, KeptImagesToLetGo};
use geometry::Scale;
use skia_safe::Canvas;

use crate::display_list_drawing::{KeptForDrawing, draw_straight_through};
use crate::frame_layers::{BandLength, FrameLayers, LayerGroupDrawing, MemoryLimit, compose_frame};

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

    pub const fn set_memory_limit(&mut self, memory_limit: MemoryLimit) {
        self.frame_layers.set_memory_limit(memory_limit);
    }

    pub const fn set_band_length(&mut self, band_length: BandLength) {
        self.frame_layers.set_band_length(band_length);
    }

    pub const fn start_frame_in_stretches(&mut self, stretches: usize) {
        self.frame_layers.start_frame_in_stretches(stretches);
    }

    pub fn let_go_of_kept_images(&mut self, which: KeptImagesToLetGo) {
        self.frame_layers.let_go_of(which);
    }

    pub const fn frame_layers(&self) -> &FrameLayers {
        &self.frame_layers
    }

    /// What the last frame did with its kept images, and the bytes kept now, or none while frames are drawn straight
    /// through.
    #[cfg(any(
        feature = "vulkan",
        feature = "metal",
        feature = "graphite-vulkan",
        feature = "graphite-metal"
    ))]
    pub fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        match self.layer_group_drawing {
            LayerGroupDrawing::StraightThrough => None,
            LayerGroupDrawing::FromKeptImages => Some(self.frame_layers.kept_image_counts()),
        }
    }

    /// Draws `display_list` onto `canvas` at `scale`, as the renderer's switch says.
    pub fn draw(&mut self, canvas: &Canvas, display_list: &DisplayList, scale: Scale) {
        let composed_from = self
            .layer_group_drawing
            .composed_from(&mut self.frame_layers);
        let kept_for_drawing = &mut self.kept_for_drawing;
        draw_with(canvas, kept_for_drawing, composed_from, display_list, scale);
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
        let mut thrown_away = FrameLayers::default();
        let composed_from = list.layer_group_drawing.composed_from(&mut thrown_away);
        let kept_for_drawing = &mut self.kept_for_drawing;
        draw_with(
            canvas,
            kept_for_drawing,
            composed_from,
            &list.display_list,
            scale,
        );
    }
}

fn draw_with(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    composed_from: Option<&mut FrameLayers>,
    display_list: &DisplayList,
    scale: Scale,
) {
    match composed_from {
        None => draw_straight_through(canvas, kept_for_drawing, display_list, scale),
        Some(layers) => compose_frame(canvas, kept_for_drawing, layers, display_list, scale),
    }
}
