use std::iter::once;

use drawing::DisplayList;
use host_contract::{EventOutcome, HostEvent, SlotKey};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf_context::LeafContext;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_segment_chosen_to_its_control(
        &mut self,
        key: SlotKey,
        event: &HostEvent,
    ) -> bool {
        if !self.last_frame_has_segmented_control_taking_presses(key) {
            return false;
        }
        once(&self.tree)
            .chain(self.open_overlays_of_views())
            .find_map(|views| views.leaf_of_slot(key))
            .is_some_and(|(leaf, place)| {
                let mut context = LeafContext::new(&mut self.requests, &leaf, place);
                leaf.platform_event(event, &mut context) == EventOutcome::Handled
            })
    }

    fn last_frame_has_segmented_control_taking_presses(&self, key: SlotKey) -> bool {
        let Some(frame) = &self.last_frame else {
            return false;
        };
        once(&frame.display_list)
            .chain(frame.sheet.as_ref().map(|sheet| &sheet.display_list))
            .flat_map(DisplayList::slots)
            .any(|laid| {
                laid.key == key && laid.takes_presses && laid.segmented_control_content().is_some()
            })
    }
}
