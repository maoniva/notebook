use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn topmost_hit_kind(&self, point: Point) -> HitKind {
        self.tree
            .topmost_open_overlay()
            .and_then(|overlay| overlay.hit_kind_at(point))
            .or_else(|| self.tree.hit_kind_at(point))
            .unwrap_or(HitKind::Background)
    }

    pub(super) fn topmost_bare_paper(&self, point: Point) -> bool {
        self.tree
            .topmost_open_overlay()
            .and_then(|overlay| overlay.bare_paper_at(point))
            .or_else(|| self.tree.bare_paper_at(point))
            .unwrap_or(true)
    }
}
