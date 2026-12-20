use geometry::Point;
use host_contract::{HostEvent, HostEventKind, PointerKind};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::Node;

/// The open overlay of views in `tree`, looked for only when one was mounted at the last layout.
pub fn open_overlay_of_views<A: Clone + 'static>(
    tree: &Node<A>,
    overlay_of_views_mounted: bool,
) -> Option<&Node<A>> {
    if overlay_of_views_mounted {
        tree.open_overlay_of_views()
    } else {
        None
    }
}

/// The views of `tree` that take a pointer or a scroll at `point`: the open overlay of views' when one of its views lies
/// there, and the tree's otherwise.
pub fn views_at<A: Clone + 'static>(
    tree: &Node<A>,
    overlay_of_views_mounted: bool,
    point: Point,
) -> &Node<A> {
    open_overlay_of_views(tree, overlay_of_views_mounted)
        .filter(|overlay| overlay.has_view_at(point))
        .unwrap_or(tree)
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn overlay_of_views_holds(&self, point: Point) -> bool {
        self.open_overlay_of_views()
            .is_some_and(|overlay| overlay.has_view_at(point))
    }

    pub(super) fn views_at(&self, point: Point) -> &Node<A> {
        views_at(&self.tree, self.overlay_of_views_mounted, point)
    }

    fn open_overlay_of_views(&self) -> Option<&Node<A>> {
        open_overlay_of_views(&self.tree, self.overlay_of_views_mounted)
    }

    pub(super) fn press_of_path_is_over(
        &self,
        path: u64,
        point: Point,
        kind: PointerKind,
    ) -> Option<bool> {
        self.open_overlay_of_views()
            .and_then(|overlay| overlay.press_of_path_is_over(path, point, kind))
            .or_else(|| self.tree.press_of_path_is_over(path, point, kind))
    }

    pub(super) fn view_of_path_lets_go(&self, path: u64) -> bool {
        self.open_overlay_of_views()
            .is_some_and(|overlay| overlay.view_of_path_lets_go(path))
            || self.tree.view_of_path_lets_go(path)
    }

    pub(super) fn offer_to_scrollers(&self, event: &HostEvent) -> bool {
        match &event.kind {
            HostEventKind::Pointer(pointer) => {
                self.views_at(pointer.position).offer_to_scrollers(event)
            }
            HostEventKind::Scroll(scroll) => {
                self.views_at(scroll.position).offer_to_scrollers(event)
            }
            HostEventKind::Started(_)
            | HostEventKind::StateChanged(_)
            | HostEventKind::Lifecycle(_)
            | HostEventKind::WindowFocus(_)
            | HostEventKind::Wake
            | HostEventKind::WokenByThread
            | HostEventKind::WindowPlaced(_)
            | HostEventKind::ScrollerMoved { .. } => {
                let overlay_took = self
                    .open_overlay_of_views()
                    .is_some_and(|overlay| overlay.offer_to_scrollers(event));
                self.tree.offer_to_scrollers(event) || overlay_took
            }
            _ => self.tree.offer_to_scrollers(event),
        }
    }
}
