use drawing::{DisplayItem, DisplayList, Group, PlatformViewSlot};
use host_contract::{HostTime, PasteControl};
use part_timing::time_part;
use reactive_values::{CheckSwitch, check_derived_values, check_switch};

use crate::animation::set_current_frame_time;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::timed_parts::BUILDING_THE_DISPLAY_LIST;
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

    pub(super) fn root_group_with_overlays(
        &mut self,
        frame: &FrameDrawing,
        paste_control: PasteControl,
    ) -> Group {
        time_part(BUILDING_THE_DISPLAY_LIST, || {
            self.untimed_root_group_with_overlays(frame, paste_control)
        })
    }

    fn untimed_root_group_with_overlays(
        &mut self,
        frame: &FrameDrawing,
        paste_control: PasteControl,
    ) -> Group {
        let mut root_group = self.tree.root_group(frame);
        for overlay in self.tree.overlays_mut() {
            root_group
                .items
                .push(DisplayItem::Group(overlay.overlay_group(frame)));
        }
        if paste_control == PasteControl::Platform
            && let Some(control) = self.tree.paste_control()
        {
            root_group.items.push(DisplayItem::PlatformViewSlot(
                PlatformViewSlot::PasteControl(control),
            ));
        }
        root_group
    }

    pub(super) fn check_frame(&mut self, display_list: &DisplayList) {
        if check_switch() == CheckSwitch::On
            && let Err(failure) = check_layer_keys(display_list)
                .and_then(|()| self.tree.check_layer_items(None))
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
