use std::rc::Rc;

use drawing::{DisplayItem, DisplayList, PlatformView, PlatformViewSlot, SlotKey};
use geometry::{Point, Rect};
use host_contract::HitKind;
use reactive_values::Readable;

use crate::view_tree::layer::{FrameDrawing, LayerContent};
use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    pub(super) fn push_platform_view_slot(
        &self,
        frame: &FrameDrawing,
        content: &mut LayerContent,
        items: &mut DisplayList,
    ) {
        let Some(in_place) = self.laid_in_place else {
            return;
        };
        let shown = in_place.get();
        content.note_stamp(in_place.newest_read_stamp());
        let Some(shown) = shown.filter(|shown| frame.host_lays(&shown.view)) else {
            return;
        };
        if self.rect.overlap(frame.shown_area).is_none() {
            return;
        }
        items.push(DisplayItem::PlatformViewSlot(PlatformViewSlot {
            key: self.slot_key(),
            view: shown.view,
            rect: Rect::new(Point::new(0.0, 0.0), self.rect.size),
            takes_presses: shown.takes_presses && !self.is_out_of_reach_in(frame),
        }));
    }

    /// Whether a finger at `point` is for a view of the platform's that takes presses there, rather than for a view of
    /// ours over it that takes one, or `None` when neither is there. What only draws is passed by. The views are taken at
    /// their laid-out size, without the scaling of a group around them, so a view that takes presses while it is scaled up
    /// would be missed at its edges, and one scaled down would claim fingers beside it.
    pub fn leaves_finger_to_platform_view_at(&self, point: Point) -> Option<bool> {
        if !self.rect.contains(point) || self.reach.is_out_of_reach() {
            return None;
        }
        if self.has_platform_view_taking_presses() {
            return Some(true);
        }
        (self.children.iter().rev())
            .find_map(|child| child.leaves_finger_to_platform_view_at(point))
            .or_else(|| self.takes_a_finger_itself().then_some(false))
    }

    fn has_platform_view_taking_presses(&self) -> bool {
        self.laid_in_place.is_some_and(|in_place| {
            in_place.with(|shown| shown.as_ref().is_some_and(|shown| shown.takes_presses))
        })
    }

    /// The key of every slot the view has, the same while the view is in its place in the tree.
    pub(super) const fn slot_key(&self) -> SlotKey {
        SlotKey(self.path)
    }

    /// The leaf of the view that has the slot `key`, and where the leaf lies.
    pub fn leaf_of_slot(&self, key: SlotKey) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if self.laid_in_place.is_some() && self.slot_key() == key {
            return (self.leaf.as_ref()).map(|leaf| (Rc::clone(leaf), self.drawn_place));
        }
        (self.children.iter()).find_map(|child| child.leaf_of_slot(key))
    }

    fn takes_a_finger_itself(&self) -> bool {
        self.scroller.is_some()
            || self.takes_presses()
            || self.is_held_from_a_press()
            || self
                .hit
                .kind
                .is_some_and(|kind| kind != HitKind::Background)
    }
}

impl FrameDrawing {
    const fn host_lays(&self, view: &PlatformView) -> bool {
        match view {
            PlatformView::PasteControl(_) => self.host_lays.paste_control,
            PlatformView::SegmentedControl(_) => self.host_lays.segmented_controls,
            PlatformView::SelectionViews => self.selection_views_leaf.is_some(),
        }
    }
}
