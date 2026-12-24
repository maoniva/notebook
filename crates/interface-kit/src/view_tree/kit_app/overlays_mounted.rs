use geometry::Point;

use crate::describing::ControlId;
use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::node::Node;

/// Which overlays the last layout mounted, so that a walk of the views looks for one only when there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlaysMounted {
    any: bool,
    any_of_views: bool,
}

impl OverlaysMounted {
    /// Adds `overlay` to the mounted ones.
    pub const fn add_mounted<A: Clone + 'static>(&mut self, overlay: &Node<A>) {
        self.any = true;
        self.any_of_views |= !overlay.is_one_leaf();
    }

    /// Whether an overlay made of views is mounted, rather than only ones of one leaf.
    pub const fn has_overlay_of_views(self) -> bool {
        self.any_of_views
    }

    /// The open overlay of views in `tree`, looked for only when one was mounted at the last layout.
    pub fn open_overlay_of_views<A: Clone + 'static>(self, tree: &Node<A>) -> Option<&Node<A>> {
        if self.any_of_views {
            tree.open_overlay_of_views()
        } else {
            None
        }
    }

    /// The open overlay of views in `tree` when the control `focused` may be in it, which spares looking through its
    /// views while the focus is on the main control or the one focused at start.
    pub fn open_overlay_of_views_that_may_hold<'tree, A: Clone + 'static>(
        self,
        tree: &'tree Node<A>,
        focus: &KeyboardFocus,
        focused: ControlId,
    ) -> Option<&'tree Node<A>> {
        if focus.may_be_in_an_overlay(focused) {
            self.open_overlay_of_views(tree)
        } else {
            None
        }
    }

    /// The views of `tree` that take a pointer or a scroll at `point`: the open overlay of views' when one of its views
    /// lies there, and the tree's otherwise.
    pub fn views_at<A: Clone + 'static>(self, tree: &Node<A>, point: Point) -> &Node<A> {
        self.open_overlay_of_views(tree)
            .filter(|overlay| overlay.has_view_at(point))
            .unwrap_or(tree)
    }

    /// Visits `tree`, then each of its overlays that is open, the topmost last.
    pub fn visit_tree_and_open<A: Clone + 'static>(
        self,
        tree: &Node<A>,
        visit: &mut impl FnMut(&Node<A>),
    ) {
        visit(tree);
        if self.any {
            tree.visit_open_overlays(visit);
        }
    }

    /// Visits `tree`, then each of its overlays, open or going, the topmost last.
    pub fn visit_tree_and_mounted<A: Clone + 'static>(
        self,
        tree: &Node<A>,
        visit: &mut impl FnMut(&Node<A>),
    ) {
        visit(tree);
        if self.any {
            tree.visit_mounted_overlays(visit);
        }
    }
}
