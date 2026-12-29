use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// What the topmost view under `point` that gives a hit kind says lies there.
    pub fn hit_kind_at(&self, point: Point) -> Option<HitKind> {
        self.topmost_answer_at(point, Self::own_hit_kind, |kind| kind)
    }

    /// Whether the topmost view under `point` that says anything of it says only paper lies there.
    pub fn bare_paper_at(&self, point: Point) -> Option<bool> {
        self.topmost_answer_at(point, Self::own_bare_paper, |kind| {
            kind == HitKind::Background
        })
    }

    fn topmost_answer_at<T>(
        &self,
        point: Point,
        own_answer: fn(&Self, Point) -> Option<T>,
        answer_of_kind: fn(HitKind) -> T,
    ) -> Option<T> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.topmost_answer_at(point, own_answer, answer_of_kind))
            .or_else(|| own_answer(self, point))
            .map(|answer| self.hit.kind_throughout.map_or(answer, answer_of_kind))
    }

    fn own_hit_kind(&self, point: Point) -> Option<HitKind> {
        self.leaf
            .as_ref()
            .and_then(|leaf| leaf.hit_kind(self.in_own_coordinates(point)))
            .or(self.hit.kind)
    }

    fn own_bare_paper(&self, point: Point) -> Option<bool> {
        self.leaf
            .as_ref()
            .and_then(|leaf| leaf.is_bare_paper(self.in_own_coordinates(point)))
            .or_else(|| self.hit.bare_paper.then_some(true))
            .or_else(|| self.hit.kind.map(|kind| kind == HitKind::Background))
            .or_else(|| self.takes_presses().then_some(false))
    }
}
