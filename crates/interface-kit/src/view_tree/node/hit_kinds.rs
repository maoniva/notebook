use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// What the topmost view under `point` that gives a hit kind says lies there.
    pub fn hit_kind_at(&self, point: Point) -> Option<HitKind> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_kind_at(point))
            .or_else(|| {
                self.leaf
                    .as_ref()
                    .and_then(|leaf| leaf.hit_kind(self.in_own_coordinates(point)))
            })
            .or(self.hit.kind)
            .map(|kind| self.hit.kind_throughout.unwrap_or(kind))
    }

    /// Whether the topmost view under `point` that says anything of it says only paper lies there.
    pub fn bare_paper_at(&self, point: Point) -> Option<bool> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.bare_paper_at(point))
            .or_else(|| {
                self.leaf
                    .as_ref()
                    .and_then(|leaf| leaf.is_bare_paper(self.in_own_coordinates(point)))
            })
            .or_else(|| self.own_surface_is_bare_paper())
            .map(|bare| {
                self.hit
                    .kind_throughout
                    .map_or(bare, |kind| kind == HitKind::Background)
            })
    }

    fn own_surface_is_bare_paper(&self) -> Option<bool> {
        if self.hit.bare_paper {
            return Some(true);
        }
        if let Some(kind) = self.hit.kind {
            return Some(kind == HitKind::Background);
        }
        let takes_presses = self.press.is_some()
            || self.on_pointer.is_some()
            || self
                .leaf
                .as_ref()
                .is_some_and(|leaf| leaf.takes_focus() || leaf.takes_pointer());
        takes_presses.then_some(false)
    }
}
