use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::Node;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn topmost_hit_kind(&self, point: Point) -> HitKind {
        if self.lies_on_a_page_that_only_scrolls(point) {
            return HitKind::ControlLettingPans;
        }
        self.topmost_answer(|node| node.hit_kind_at(point))
            .unwrap_or(HitKind::Background)
    }

    pub(super) fn topmost_bare_paper(&self, point: Point) -> bool {
        self.topmost_answer(|node| node.bare_paper_at(point))
            .unwrap_or(true)
    }

    pub(super) fn finger_is_left_to_platform_view(&self, point: Point) -> bool {
        !self.lies_on_a_page_that_only_scrolls(point)
            && !self.overlays_mounted.one_leaf_is_topmost(&self.tree)
            && !self.closes_overlay_of_views_by_a_press_at(point)
            && self
                .views_at(point)
                .leaves_finger_to_platform_view_at(point)
                .unwrap_or(false)
    }

    fn topmost_answer<T>(&self, ask: impl Fn(&Node<A>) -> Option<T>) -> Option<T> {
        let mut topmost = None;
        self.tree
            .visit_open_overlays(&mut |open| topmost = ask(open).or_else(|| topmost.take()));
        topmost.or_else(|| ask(&self.tree))
    }
}
