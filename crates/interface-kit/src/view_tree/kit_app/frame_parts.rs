use drawing::{DisplayItem, DisplayList, Group};
use host_contract::HostTime;
use reactive_values::{CheckSwitch, check_derived_values, check_switch};

use crate::animation::set_current_frame_time;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::layer::{FrameDrawing, check_layer_keys};

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn move_on_to_frame(&mut self, time: HostTime) {
        set_current_frame_time(self.frame_time, time);
        self.frame_time.set(time);
        self.now = time;
        if let Some(pending) = &mut self.actions_pending {
            self.actions_applied = std::mem::take(pending);
        }
        self.tree.advance_wrapped(time);
        self.tree.advance_scrollers(time);
        self.stamp();
    }

    pub(super) fn groups_with_overlays(
        &mut self,
        frame: &FrameDrawing,
        over_selection_from: Option<usize>,
    ) -> (Group, DisplayList) {
        let (mut root_group, mut over_selection) =
            self.tree.root_groups(frame, over_selection_from);
        for overlay in self.tree.overlays_mut() {
            let group = DisplayItem::Group(overlay.overlay_group(frame));
            if over_selection_from.is_some() {
                over_selection.push(group);
            } else {
                root_group.items.push(group);
            }
        }
        (root_group, over_selection)
    }

    pub(super) fn check_frame(
        &mut self,
        display_list: &DisplayList,
        over_selection_from: Option<usize>,
    ) {
        if check_switch() == CheckSwitch::On
            && let Err(failure) = check_layer_keys(display_list)
                .and_then(|()| self.tree.check_root_layer_items(over_selection_from))
                .and_then(|()| {
                    self.tree
                        .overlays_mut()
                        .into_iter()
                        .try_for_each(|overlay| overlay.check_layer_items(None))
                })
        {
            panic!("{failure}");
        }
        if let Err(missed) = check_derived_values() {
            panic!("{missed}");
        }
    }
}
