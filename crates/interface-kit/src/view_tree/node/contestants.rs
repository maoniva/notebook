use geometry::Point;
use host_contract::{HitKind, HostEvent, PointerKind};

use crate::gestures::Contestant;
use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// The recognizers that take part in the contest of a touch of `kind` that goes down at `point`, from the innermost
    /// view's out.
    ///
    /// They are those of the topmost view there that takes a touch and of the views around it, then the scrollers whose
    /// region holds the point and that are not around it, unless the toolbar lies there. A mouse's press goes to the
    /// topmost view's own gestures alone.
    pub fn contestants_at(&self, point: Point, kind: PointerKind) -> Vec<Contestant<A>> {
        let mut from_topmost = Vec::new();
        self.gather_topmost_taker_and_around(point, &mut from_topmost);
        if kind == PointerKind::Mouse {
            return from_topmost
                .first()
                .map(|topmost| topmost.declared_contestants())
                .unwrap_or_default();
        }
        let mut contestants: Vec<Contestant<A>> = from_topmost
            .iter()
            .flat_map(|view| view.own_contestants())
            .collect();
        if self.hit_kind_at(point) != Some(HitKind::Toolbar) {
            let around: Vec<u64> = from_topmost.iter().map(|view| view.path).collect();
            self.gather_scrollers_not_around(point, &around, &mut contestants);
        }
        contestants
    }

    fn gather_topmost_taker_and_around<'tree>(
        &'tree self,
        point: Point,
        from_topmost: &mut Vec<&'tree Self>,
    ) -> bool {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return false;
        }
        let takes = self
            .children
            .iter()
            .rev()
            .any(|child| child.gather_topmost_taker_and_around(point, from_topmost))
            || self.takes_a_touch_itself();
        if takes {
            from_topmost.push(self);
        }
        takes
    }

    fn takes_a_touch_itself(&self) -> bool {
        !self.gestures.is_empty()
            || self.takes_a_press_the_older_way()
            || self
                .hit
                .kind
                .is_some_and(|kind| kind != HitKind::Background)
            || self.scroller.is_some()
            || self.motion.drag.is_some()
            || self.panes.is_some()
    }

    fn takes_a_press_the_older_way(&self) -> bool {
        self.press.is_some()
            || self.on_pointer.is_some()
            || self.list.is_some()
            || (self.leaf.as_ref()).is_some_and(|leaf| leaf.takes_pointer() || leaf.takes_focus())
    }

    fn own_contestants(&self) -> Vec<Contestant<A>> {
        let mut own = self.declared_contestants();
        own.extend(self.own_scroller_as_contestant());
        if self.takes_a_press_the_older_way() {
            own.push(Contestant::older_press(self.path, self.shown_name()));
        }
        own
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

    /// The views inside this one from the topmost down to the first that declares a gesture at `point`, since what lies
    /// behind that one takes no part in a touch there.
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
