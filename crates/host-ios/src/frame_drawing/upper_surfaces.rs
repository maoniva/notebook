use host_apple::{AreaSurfaces, LayerDrawing, SlotArea};
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::UIView;

use super::{FrameDrawing, SheetDrawing};
use crate::platform_views_in_place::PlatformViewsInPlace;

/// The views of one area that hold its upper surfaces, each right over the platform's views it holds them over.
#[derive(Debug)]
pub struct UpperSurfaceHolders<'area> {
    /// The view over the platform's selection views and under the area's other views of the platform's.
    pub over_selection: &'area UIView,
    /// The area's paste controls and segmented controls, each with a view over it, once the area has them.
    pub in_place: Option<&'area PlatformViewsInPlace>,
}

impl FrameDrawing {
    /// Puts each upper surface of `area` in the one of its `holders` that lies over the platform's views it lies over,
    /// with the commit that presents it. One over a view that is not laid yet stays where it was until the pass that lays
    /// that view.
    pub fn hold_upper_surfaces(&self, area: SlotArea, holders: &UpperSurfaceHolders<'_>) {
        let surfaces = match area {
            SlotArea::App => self.layer_drawing.as_ref().map(LayerDrawing::app_area),
            SlotArea::Sheet => self.sheet.as_ref().map(SheetDrawing::surfaces),
        };
        if let Some(surfaces) = surfaces {
            holders.hold(surfaces);
        }
    }
}

impl UpperSurfaceHolders<'_> {
    fn hold(&self, surfaces: &AreaSurfaces) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for upper in surfaces.upper() {
            let frontmost_in_place =
                (upper.views_under.iter()).rfind(|laid| laid.view.is_laid_by_host());
            match (frontmost_in_place, self.in_place) {
                (None, _) => hold_in(self.over_selection, upper.layer),
                (Some(laid), Some(in_place)) => {
                    in_place.with_view_over(laid.key, |view| hold_in(view, upper.layer));
                }
                (Some(_), None) => {}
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
