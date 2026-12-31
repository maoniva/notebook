use std::rc::Rc;

use geometry::Point;
use host_contract::{HitKind, HostEvent, PointerEvent, PointerKind, ScrollerName};

use crate::describing::moved_from_place;
use crate::gestures::{Contestant, OlderGesture};
use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// The recognizers that take part in the contest of a touch of `kind` that goes down at `point`, from the innermost
    /// view's out.
    ///
    /// They are those of the topmost view there that takes a touch and of the views around it, then the scrollers whose
    /// region holds the point and that are not around it, unless the toolbar lies there. A mouse's press goes to the
    /// gestures that the topmost view that takes one declares, and a scroller takes none.
    pub fn contestants_at(&self, point: Point, kind: PointerKind) -> Vec<Contestant<A>> {
        let mut from_topmost = Vec::new();
        self.gather_topmost_taker_and_around(point, kind, &mut from_topmost);
        if kind == PointerKind::Mouse {
            return from_topmost
                .first()
                .map(|topmost| topmost.declared_contestants())
                .unwrap_or_default();
        }
        let mut contestants: Vec<Contestant<A>> = from_topmost
            .iter()
            .flat_map(|view| view.own_contestants(point))
            .collect();
        if self.hit_kind_at(point) != Some(HitKind::Toolbar) {
            let around: Vec<u64> = from_topmost.iter().map(|view| view.path).collect();
            self.gather_scrollers_not_around(point, &around, &mut contestants);
        }
        contestants
    }

    /// Whether the scroller `name` of one of these views takes part in a finger's touch at `point`: the toolbar keeps the
    /// finger from those that are not around the topmost view there. `None` when none of these views has it.
    pub fn scroller_takes_part_at(&self, point: Point, name: ScrollerName) -> Option<bool> {
        let path = self.path_of_scroller(name)?;
        let mut from_topmost = Vec::new();
        self.gather_topmost_taker_and_around(point, PointerKind::Finger, &mut from_topmost);
        Some(
            self.hit_kind_at(point) != Some(HitKind::Toolbar)
                || from_topmost.iter().any(|view| view.path == path),
        )
    }

    fn path_of_scroller(&self, name: ScrollerName) -> Option<u64> {
        (self.scroller.as_ref())
            .filter(|scroller| scroller.is_named(name))
            .map(|_| self.path)
            .or_else(|| (self.children.iter()).find_map(|child| child.path_of_scroller(name)))
    }

    fn gather_topmost_taker_and_around<'tree>(
        &'tree self,
        point: Point,
        kind: PointerKind,
        from_topmost: &mut Vec<&'tree Self>,
    ) -> bool {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return false;
        }
        let takes = self
            .children
            .iter()
            .rev()
            .any(|child| child.gather_topmost_taker_and_around(point, kind, from_topmost))
            || self.takes_a_touch_itself(kind);
        if takes {
            from_topmost.push(self);
        }
        takes
    }

    fn takes_a_touch_itself(&self, kind: PointerKind) -> bool {
        let is_finger = kind != PointerKind::Mouse;
        !self.gestures.is_empty()
            || self.press.is_some()
            || self.on_pointer.is_some()
            || self.has_a_leaf_that_takes_presses()
            || self
                .hit
                .kind
                .is_some_and(|kind| kind != HitKind::Background)
            || (self.motion.drag.as_ref()).is_some_and(|drag| is_finger || !drag.start.is_pull())
            || is_finger && (self.scroller.is_some() || self.panes.is_some())
    }

    fn has_a_leaf_that_takes_presses(&self) -> bool {
        (self.leaf.as_ref()).is_some_and(|leaf| leaf.takes_pointer() || leaf.takes_focus())
    }

    fn own_contestants(&self, point: Point) -> Vec<Contestant<A>> {
        let mut own = self.declared_contestants();
        let as_contestant = |gesture| Contestant::older(self.path, self.shown_name(), gesture);
        own.extend(self.older_drags(point).into_iter().map(as_contestant));
        own.extend(self.own_scroller_as_contestant());
        if self.press_taking.menu_under_a_finger.is_some() || self.list.is_some() {
            own.push(as_contestant(OlderGesture::Hold));
        }
        if self.press.is_some() {
            own.push(as_contestant(OlderGesture::Press));
        }
        if self.has_a_leaf_that_takes_presses() {
            own.push(as_contestant(OlderGesture::LeafPress));
        }
        own
    }

    fn older_drags(&self, down_at: Point) -> Vec<OlderGesture> {
        let mut drags = Vec::new();
        if let Some(leaf) = self.leaf.clone().filter(|leaf| leaf.takes_pointer()) {
            let place = self.drawn_place;
            drags.push(OlderGesture::Drag(
                "drag",
                Box::new(move |event| {
                    leaf.keeps_finger_from_scrolling(&PointerEvent {
                        position: moved_from_place(event.position, place),
                        ..*event
                    })
                }),
            ));
        }
        if let Some(drag) =
            (self.motion.drag.as_ref()).filter(|drag| self.lets_a_pointer_begin(drag))
        {
            let (axis, start) = (drag.axis, drag.start);
            drags.push(OlderGesture::Drag(
                "drag",
                Box::new(move |event| start.takes_move(axis, down_at, event.position)),
            ));
        }
        if let Some(swiping) = self
            .list
            .as_ref()
            .map(|list| Rc::clone(&list.parts.swiping))
        {
            drags.push(OlderGesture::Drag(
                "swipe",
                Box::new(move |event| {
                    event.position.x - down_at.x >= FINGER_DRAG_DISTANCE
                        && swiping.finger_leans_into_swipe(event)
                }),
            ));
        }
        if let Some(place) = self.panes.as_ref().map(|panes| panes.place) {
            drags.push(OlderGesture::Drag(
                "pan",
                Box::new(move |event| place.finger_leans_into_pan(event)),
            ));
        }
        drags
    }

    fn declared_contestants(&self) -> Vec<Contestant<A>> {
        let (double_taps, others): (Vec<_>, Vec<_>) = self
            .gestures
            .iter()
            .partition(|gesture| gesture.is_double_tap());
        double_taps
            .into_iter()
            .chain(others)
            .map(|gesture| Contestant::declared(self.path, self.shown_name(), gesture))
            .collect()
    }

    fn own_scroller_as_contestant(&self) -> Option<Contestant<A>> {
        self.scroller
            .as_ref()
            .filter(|scroller| scroller.is_scrolled_by_the_app())
            .map(|scroller| Contestant::scroller(self.path, self.shown_name(), scroller.axis()))
    }

    fn gather_scrollers_not_around(
        &self,
        point: Point,
        around: &[u64],
        contestants: &mut Vec<Contestant<A>>,
    ) {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return;
        }
        for child in self.children.iter().rev() {
            child.gather_scrollers_not_around(point, around, contestants);
        }
        if !around.contains(&self.path) {
            contestants.extend(self.own_scroller_as_contestant());
        }
    }

    pub(super) fn children_down_to_a_gesture_at(
        &self,
        point: Point,
    ) -> impl Iterator<Item = &Self> {
        let mut lies_behind = false;
        self.children.iter().rev().take_while(move |child| {
            let is_reached = !lies_behind;
            lies_behind = lies_behind || child.declares_a_gesture_at(point);
            is_reached
        })
    }

    fn declares_a_gesture_at(&self, point: Point) -> bool {
        !self.reach.is_out_of_reach()
            && self.rect.contains(point)
            && (!self.gestures.is_empty()
                || self
                    .children
                    .iter()
                    .any(|child| child.declares_a_gesture_at(point)))
    }

    /// Whether the view at `path` is in this view's subtree and within reach.
    pub fn holds_path_in_reach(&self, path: u64) -> bool {
        !self.reach.is_out_of_reach()
            && (self.path == path
                || self
                    .children
                    .iter()
                    .any(|child| child.holds_path_in_reach(path)))
    }

    /// Offers `event` to the scroller of the scroll view at `path` alone.
    pub fn offer_to_scroller_of_path(&self, path: u64, event: &HostEvent) {
        if self.path == path {
            if let Some(scroller) = &self.scroller {
                self.offer_to_own_scroller(scroller, event, &mut Vec::new());
            }
            return;
        }
        for child in &self.children {
            child.offer_to_scroller_of_path(path, event);
        }
    }
}
