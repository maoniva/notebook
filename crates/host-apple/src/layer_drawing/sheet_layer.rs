use drawing::FrameSize;
use geometry::{Scale, device_pixels_nearest};
use host_contract::SheetFrame;
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::{CAMetalLayer, CATransaction};

use super::{LayerDrawing, NotPresented, fit_layer, next_texture, presenting_layer};

impl LayerDrawing {
    /// A new opaque layer for what the app draws in a platform sheet, for a view inside the sheet to hold and
    /// [`Self::draw_sheet`] to draw onto, with the renderer that draws the app area.
    #[must_use]
    pub fn sheet_layer(&self) -> Retained<CAMetalLayer> {
        let layer = presenting_layer(&self.renderer);
        layer.setOpaque(true);
        layer
    }

    /// Draws `sheet` at `scale` onto `layer`, made by [`Self::sheet_layer`], whose frame becomes the sheet area's
    /// size at its view's top left corner, and presents it with the commit that follows.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when it did not reach the layer, which keeps the picture it had.
    pub fn draw_sheet(
        &mut self,
        sheet: &SheetFrame,
        scale: Scale,
        layer: &CAMetalLayer,
    ) -> Result<(), NotPresented> {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = self.draw_and_present_sheet(sheet, scale, layer);
        CATransaction::commit();
        presented
    }

    fn draw_and_present_sheet(
        &mut self,
        sheet: &SheetFrame,
        scale: Scale,
        layer: &CAMetalLayer,
    ) -> Result<(), NotPresented> {
        let size = FrameSize {
            width: device_pixels_nearest(f64::from(sheet.size.width), f64::from(scale.0)),
            height: device_pixels_nearest(f64::from(sheet.size.height), f64::from(scale.0)),
        };
        fit_layer(layer, scale, size);
        let (drawable, mut texture) = next_texture(layer)?;
        self.draw_onto(&sheet.display_list, scale, &mut texture)?;
        self.present(&[drawable])?;
        layer.setFrame(CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(f64::from(sheet.size.width), f64::from(sheet.size.height)),
        ));
        Ok(())
    }
}
