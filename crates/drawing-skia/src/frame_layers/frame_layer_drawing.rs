use super::{BandLength, LayerGroupDrawing};

/// How a host's renderer draws the layer groups of the app's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameLayerDrawing {
    /// Whether the frames are drawn straight through or from kept images, as the program people run draws them.
    pub layer_group_drawing: LayerGroupDrawing,
    /// How long each band of a layer larger than the frame is.
    pub band_length: BandLength,
}

impl FrameLayerDrawing {
    /// Every frame drawn straight through or not, with bands of `band_length` points, or of the renderer's own length
    /// when it is `None`.
    #[must_use]
    pub fn of_switches(straight_through: bool, band_length: Option<u16>) -> Self {
        Self {
            layer_group_drawing: LayerGroupDrawing::from_kept_images_unless(straight_through),
            band_length: BandLength::of_points(band_length),
        }
    }
}

impl Default for FrameLayerDrawing {
    fn default() -> Self {
        Self::of_switches(false, None)
    }
}
