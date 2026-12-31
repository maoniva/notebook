use host_contract::SheetFrame;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::CATransaction;

use super::area_surfaces::{AreaDrawing, device_pixels_of};
use super::{AreaSurfaces, DrawnOntoSurfaces, LayerDrawing, NotPresented};
use geometry::Scale;

impl LayerDrawing {
    /// New surfaces for what the app draws in a platform sheet, which [`Self::draw_sheet`] draws onto with the renderer
    /// that draws the app area. The main one is see-through too, so that the sheet's own background shows behind what
    /// the app draws.
    #[must_use]
    pub fn sheet_surfaces(&self) -> AreaSurfaces {
        AreaSurfaces::new(&self.renderer, false)
    }

    /// Draws `sheet` at `scale` onto `surfaces`, the main one of which becomes the sheet area's size at its view's top
    /// left corner, and presents them with the commit that follows. Says what it drew onto.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when it did not reach every surface it needs, which then all keep the picture they had.
    pub fn draw_sheet(
        &mut self,
        sheet: &SheetFrame,
        scale: Scale,
        surfaces: &mut AreaSurfaces,
    ) -> Result<DrawnOntoSurfaces, NotPresented> {
        let area = AreaDrawing {
            display_list: &sheet.display_list,
            size: sheet.size,
            scale,
            pixels: device_pixels_of(sheet.size, scale),
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = surfaces.draw(&mut self.renderer, &area, false);
        if presented.is_ok() {
            surfaces.main().setFrame(CGRect::new(
                CGPoint::new(0.0, 0.0),
                CGSize::new(f64::from(sheet.size.width), f64::from(sheet.size.height)),
            ));
        }
        CATransaction::commit();
        presented.map(|presented| presented.drawn)
    }
}
