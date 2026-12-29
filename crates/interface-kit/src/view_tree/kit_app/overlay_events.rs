use std::rc::Rc;

use geometry::Point;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, InputSelection, PointerEvent, PointerKind,
    PointerPhase, ScrollEvent,
};

use crate::describing::{ControlId, moved_from_place};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf::{Leaf, holds_text_input};
use crate::view_tree::leaf_context::LeafContext;
use crate::view_tree::node::OverlayTextInput;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn outcome_an_overlay_settles(&mut self, event: &HostEvent) -> Option<EventOutcome> {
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
                leaf.platform_event(event, &mut context)
            }
            _ => return None,
        };
        drop(context);
        let taken = outcome == EventOutcome::Handled;
        if let (true, HostEventKind::Pointer(pointer)) = (taken, &event.kind) {
            self.leaf_hold = None;
            self.pointer_with_taken_press = None;
            let point = match pointer.phase {
                PointerPhase::Leave | PointerPhase::Cancel => None,
                _ => (pointer.kind != PointerKind::Finger).then_some(pointer.position),
            };
            self.tree.show_views_of_hovered_row(point);
        }
        (taken || leaf.is_modal()).then_some(outcome)
    }

    pub(super) fn action_of_the_app_for(&self, event: &HostEvent) -> Option<A> {
        let kept_by_a_modal_overlay =
            matches!(event.kind, HostEventKind::Pointer(_)) && self.a_modal_overlay_is_open();
        if kept_by_a_modal_overlay {
            return None;
        }
        (self.other_events)(self.model(), event)
    }

    pub(super) fn topmost_overlay_leaf_takes_keys_before_text_input(&self) -> bool {
        self.tree
            .open_overlay_leaf()
            .is_some_and(|(leaf, _)| leaf.takes_keys_before_text_input())
    }

    /// The selection of the text field that takes typing, in UTF-8 bytes of its text: the topmost open overlay's when
    /// that is one leaf with a field, such as a dialog, else the focused field of an open overlay of views that no
    /// overlay of one leaf lies over, else the tree's focused field.
    #[must_use]
    pub fn focused_field_selection(&self) -> Option<InputSelection> {
        let (_, leaf, _) = self
            .text_input_leaf()
            .filter(|(_, leaf, _)| holds_text_input(leaf.as_ref()))?;
        leaf.text_input().map(|document| document.selection())
    }

    pub(super) fn a_field_takes_typing(&self) -> bool {
        self.text_input_leaf()
            .is_some_and(|(_, leaf, _)| holds_text_input(leaf.as_ref()))
    }

    pub(super) fn text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        match self.tree.text_input_of_topmost_overlay() {
            OverlayTextInput::Held(control, leaf, place) => return Some((control, leaf, place)),
            OverlayTextInput::StoppedUnderIt => return None,
            OverlayTextInput::NotHeld => {}
        }
        let focused = self.focus.focused();
        self.focused_leaf_of_uncovered_overlay_of_views(focused)
            .or_else(|| self.tree.focused_leaf(focused))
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
            .or_else(|| self.focused_leaf_of_overlay_of_views(control))
            .or_else(|| self.tree.focused_leaf(control))
    }
}
