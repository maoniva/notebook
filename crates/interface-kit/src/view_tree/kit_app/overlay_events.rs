use std::rc::Rc;

use geometry::Point;
use host_contract::{EventOutcome, HostEvent, HostEventKind, PointerEvent, ScrollEvent};

use crate::describing::{ControlId, moved_from_place};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::leaf_context::LeafContext;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// Offers the topmost open overlay an event of input before anything else, and says whether it took it. An
    /// overlay that took a pointer leaves no view of the tree holding it.
    pub(super) fn offer_to_overlay(&mut self, event: &HostEvent) -> bool {
        let Some((leaf, place)) = self.tree.open_overlay_leaf() else {
            return false;
        };
        let mut context = LeafContext::new(&mut self.requests, &leaf, place);
        let outcome = match &event.kind {
            HostEventKind::Pointer(pointer) => {
                let own = PointerEvent {
                    position: moved_from_place(pointer.position, place),
                    ..*pointer
                };
                leaf.pointer(&own, event.time, &mut context)
            }
            HostEventKind::Key(key) => leaf.key(key, &mut context),
            HostEventKind::TextCommand(command) => leaf.text_command(*command, &mut context),
            HostEventKind::Scroll(scroll) => {
                let own = ScrollEvent {
                    position: moved_from_place(scroll.position, place),
                    ..*scroll
                };
                leaf.scroll(&own, &mut context)
            }
            _ => return false,
        };
        let taken = outcome == EventOutcome::Handled;
        if taken && matches!(event.kind, HostEventKind::Pointer(_)) {
            self.pointer_holder = None;
            self.views_pointer = None;
        }
        taken
    }

    /// The leaf that takes the host's text input, with the control the kit follows it by: the topmost open overlay's,
    /// if it holds a text input document, or else the focused view's.
    pub(super) fn text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        if let Some(overlay) = self.tree.overlay_text_input_leaf() {
            return Some(overlay);
        }
        let focused = self.focus.focused();
        self.tree
            .focused_leaf(focused)
            .map(|(leaf, place)| (focused, leaf, place))
    }

    /// The leaf of `control`, which held the host's text input: an overlay's, or a focused view's.
    pub(super) fn leaf_of_input_control(
        &self,
        control: ControlId,
    ) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.tree
            .overlay_text_input_leaf()
            .filter(|(overlay, _, _)| *overlay == control)
            .map(|(_, leaf, place)| (leaf, place))
            .or_else(|| self.tree.focused_leaf(control))
    }
}
