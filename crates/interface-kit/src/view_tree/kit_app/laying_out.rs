use geometry::{Point, Rect, Size};
use part_timing::time_part;
use taffy::prelude::length;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::overlays_mounted::OverlaysMounted;
use crate::view_tree::kit_app::timed_parts::{LAYOUT, VIEW_TREE_UPDATE};
use crate::view_tree::node::{Mounting, ParentPlace, compute_layout};

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn lay_out(&mut self, area: Size, scale: f32) {
        let overlay_with_focus = self.overlay_with_focus_and_those_under_it();
        time_part(LAYOUT, || self.untimed_lay_out(area, scale));
        if let Some(overlay) = overlay_with_focus {
            self.give_focus_back_once_closed(&overlay);
        }
        self.note_focus_way_into_overlays();
        self.focus_overlays_just_opened();
    }

    fn untimed_lay_out(&mut self, area: Size, scale: f32) {
        let mounting = Mounting {
            frame: self.frame,
            time: self.now,
            host_state: self.host_state.clone(),
        };
        let root = time_part(VIEW_TREE_UPDATE, || {
            self.tree.update_layout_tree(&mut self.layouts, &mounting)
        });
        if self.laid_out_area != Some(area) {
            let mut style = self.tree.style.taffy_style();
            style.size = taffy::Size {
                width: length(area.width),
                height: length(area.height),
            };
            self.layouts
                .set_style(root, style)
                .expect("the root's layout node is in the layout tree");
            self.laid_out_area = Some(area);
        }
        compute_layout(&mut self.layouts, root, area);
        let app_area = Rect::new(Point::new(0.0, 0.0), area);
        let place = ParentPlace::of_area(app_area, scale, self.host_state.clone());
        let place_in_sheet = self.place_in_sheet(scale);
        self.tree.read_layout(&mut self.layouts, &place);
        self.overlays_mounted = OverlaysMounted::default();
        self.tree.visit_mounted_overlays_mut(&mut |overlay| {
            let place = (place_in_sheet.as_ref())
                .filter(|_| overlay.lies_in_sheet())
                .unwrap_or(&place);
            overlay.lay_out_overlay(&mut self.layouts, place);
            self.overlays_mounted.add_mounted(overlay);
        });
    }
}
