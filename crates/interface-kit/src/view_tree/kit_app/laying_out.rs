use geometry::{Point, Rect, Size};
use part_timing::time_part;
use taffy::prelude::length;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::timed_parts::{LAYOUT, VIEW_TREE_UPDATE};
use crate::view_tree::node::{Mounting, ParentPlace, compute_layout};

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn lay_out(&mut self, area: Size, scale: f32) {
        time_part(LAYOUT, || {
            let held = self.overlay_holding_focus();
            self.untimed_lay_out(area, scale);
            if let Some(held) = held {
                self.give_focus_back_once_closed(held);
            }
        });
    }

    fn untimed_lay_out(&mut self, area: Size, scale: f32) {
        let mounting = Mounting {
            frame: self.frame,
            time: self.now,
            host_state: self.host_state.kept_state(),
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
        let origin = Point::new(0.0, 0.0);
        let place = ParentPlace {
            origin,
            in_layer: origin,
            layer_drawn: origin,
            shown: Rect::new(origin, area),
            scale,
            host_state: self.host_state.clone(),
            out_of_reach: false,
        };
        self.tree.read_layout(&mut self.layouts, &place);
        self.overlay_of_views_mounted = false;
        for overlay in self.tree.overlays_mut() {
            overlay.lay_out_overlay(&mut self.layouts, area, place.clone());
            self.overlay_of_views_mounted |= !overlay.is_one_leaf();
        }
    }
}
