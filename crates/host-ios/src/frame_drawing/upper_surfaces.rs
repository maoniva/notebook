use host_apple::AreaSurfaces;
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::UIView;

use super::FrameDrawing;
use crate::paste_control::PasteControls;

/// The views of one area that hold its upper surfaces, each right over the platform's views it holds them over.
#[derive(Debug)]
pub struct UpperSurfaceHolders<'area> {
    /// The view over the platform's selection views and under its paste controls.
    pub over_selection: &'area UIView,
    /// The area's paste controls, each with a view over it, once the area has them.
    pub paste_controls: Option<&'area PasteControls>,
}

impl FrameDrawing {
    /// Puts each upper surface of the app area in the one of `holders` that lies over the platform's views it lies over,
    /// with the commit that presents it.
    pub fn hold_upper_surfaces(&self, holders: &UpperSurfaceHolders<'_>) {
        if let Some(layer_drawing) = &self.layer_drawing {
            holders.hold(layer_drawing.app_area());
        }
    }

    /// Does for the platform sheet what [`Self::hold_upper_surfaces`] does for the app area.
    pub fn hold_upper_surfaces_in_sheet(&self, holders: &UpperSurfaceHolders<'_>) {
        if let Some(sheet) = &self.sheet {
            holders.hold(sheet.surfaces());
        }
    }
}

impl UpperSurfaceHolders<'_> {
    fn hold(&self, surfaces: &AreaSurfaces) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for upper in surfaces.upper() {
            let paste_controls_under = (upper.views_under.iter())
                .filter(|laid| laid.paste_control_colours().is_some())
                .count();
            if paste_controls_under == 0 {
                hold_in(self.over_selection, upper.layer);
            } else if let Some(paste_controls) = self.paste_controls {
                paste_controls
                    .with_view_over(paste_controls_under, |view| hold_in(view, upper.layer));
            }
        }
        CATransaction::commit();
    }
}

fn hold_in(view: &UIView, layer: &objc2_quartz_core::CAMetalLayer) {
    let holder = view.layer();
    if layer.superlayer().as_deref() != Some(&*holder) {
        holder.addSublayer(layer);
    }
}
