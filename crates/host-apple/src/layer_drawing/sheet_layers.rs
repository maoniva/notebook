use drawing::FrameSize;
use geometry::{Scale, device_pixels_nearest};
use host_contract::SheetFrame;
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::{CAMetalLayer, CATransaction};

use super::around_selection::LayersAroundSelection;
use super::{DrawnInStretches, LayerDrawing, NotPresented, presenting_layer};

/// The two layers what the app draws in a platform sheet goes onto, one under the platform's selection views and one
/// over them.
///
/// Both are see-through, so that the sheet's own background shows behind what the app draws.
pub struct SheetLayers {
    under_selection: Retained<CAMetalLayer>,
    over_selection: Retained<CAMetalLayer>,
}

impl std::fmt::Debug for SheetLayers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SheetLayers").finish_non_exhaustive()
    }
}

impl SheetLayers {
    /// The layer under the selection views, for a view inside the sheet to hold.
    #[must_use]
    pub fn under_selection(&self) -> &CAMetalLayer {
        &self.under_selection
    }

    /// The layer over the selection views, for a view that lies over them in the sheet to hold. It is hidden while the
    /// sheet draws nothing over them.
    #[must_use]
    pub fn over_selection(&self) -> &CAMetalLayer {
        &self.over_selection
    }
}

impl LayerDrawing {
    /// New layers for what the app draws in a platform sheet, which [`Self::draw_sheet`] draws onto with the renderer
    /// that draws the app area.
    #[must_use]
    pub fn sheet_layers(&self) -> SheetLayers {
        let under_selection = presenting_layer(&self.renderer);
        under_selection.setOpaque(false);
        let over_selection = presenting_layer(&self.renderer);
        over_selection.setOpaque(false);
        over_selection.setHidden(true);
        SheetLayers {
            under_selection,
            over_selection,
        }
    }

    /// Draws `sheet` at `scale` onto `layers`, whose frames become the sheet area's size at their views' top left
    /// corners, and presents them with the commit that follows. What the sheet draws after its slot for the platform's
    /// selection views goes onto the layer over them. Gives how many stretches it drew.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when it did not reach a layer, which keeps the picture it had.
    pub fn draw_sheet(
        &mut self,
        sheet: &SheetFrame,
        scale: Scale,
        layers: &SheetLayers,
    ) -> Result<DrawnInStretches, NotPresented> {
        let size = FrameSize {
            width: device_pixels_nearest(f64::from(sheet.size.width), f64::from(scale.0)),
            height: device_pixels_nearest(f64::from(sheet.size.height), f64::from(scale.0)),
        };
        let around_selection = LayersAroundSelection {
            under: layers.under_selection.clone(),
            over: Some(layers.over_selection.clone()),
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented =
            self.draw_around_selection(&sheet.display_list, scale, size, &around_selection);
        if presented.is_ok() {
            let frame = CGRect::new(
                CGPoint::new(0.0, 0.0),
                CGSize::new(f64::from(sheet.size.width), f64::from(sheet.size.height)),
            );
            layers.under_selection.setFrame(frame);
            layers.over_selection.setFrame(frame);
        }
        CATransaction::commit();
        presented.map(|presented| presented.drawn)
    }
}
