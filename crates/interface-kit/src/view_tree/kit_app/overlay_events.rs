use std::rc::Rc;

use geometry::Point;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, InputSelection, PointerEvent, PointerKind,
    PointerPhase, ScrollEvent,
};

use crate::describing::{ControlId, moved_from_place};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::leaf_context::LeafContext;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// Offers `event` to the topmost open overlay, and says how it settled, if it did: taken, or for a modal overlay
    /// an input event it left, which goes back to the host, such as a typed key its field takes through the host's
    /// text input.
    pub(super) fn offer_to_overlay(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let (leaf, place) = self.tree.open_overlay_leaf()?;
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
            HostEventKind::EditMenuWanted { .. } | HostEventKind::PlatformPasteControlPressed => {
                leaf.platform_edit(event, &mut context)
            }
            _ => return None,
        };
        let taken = outcome == EventOutcome::Handled;
        if let (true, HostEventKind::Pointer(pointer)) = (taken, &event.kind) {
            self.pointer_holder = None;
            self.views_pointer = None;
            let point = match pointer.phase {
                PointerPhase::Leave | PointerPhase::Cancel => None,
                _ => (pointer.kind != PointerKind::Finger).then_some(pointer.position),
            };
            self.tree.set_hovered(point, false);
        }
        (taken || leaf.is_modal()).then_some(outcome)
    }

    /// The selection of the text field of the kit's views that has the keyboard's focus, an open overlay's first, in
    /// UTF-8 bytes of its text.
    #[must_use]
    pub fn focused_field_selection(&self) -> Option<InputSelection> {
        let (_, leaf, _) = self
            .text_input_leaf()
            .filter(|(_, leaf, _)| leaf.text_input_content_type().is_some())?;
        leaf.text_input().map(|document| document.selection())
    }

    pub(super) fn text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        if let Some(overlay) = self.tree.overlay_text_input_leaf() {
            return Some(overlay);
        }
        let focused = self.focus.focused();
        self.tree
            .focused_leaf(focused)
            .map(|(leaf, place)| (focused, leaf, place))
    }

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
