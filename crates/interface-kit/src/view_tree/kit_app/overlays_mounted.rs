use geometry::Point;

use crate::describing::ControlId;
use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::node::Node;
use crate::view_tree::views_seen::TextInputUnderOverlay;

/// How many overlays the last layout mounted, and whether one of views may have the focus as it opens, so that a walk
/// of the views looks for one only when there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlaysMounted {
    of_one_leaf: usize,
    of_views: usize,
    may_be_focused_at_start: bool,
}

impl OverlaysMounted {
    /// Adds `overlay` to the mounted ones.
    pub const fn add_mounted<A: Clone + 'static>(&mut self, overlay: &Node<A>) {
        if overlay.is_one_leaf() {
            self.of_one_leaf += 1;
        } else {
            self.of_views += 1;
            self.may_be_focused_at_start |= overlay.may_be_focused_at_start();
        }
    }

    /// Whether an overlay of either kind is mounted.
    pub const fn has_overlay(self) -> bool {
        self.of_one_leaf + self.of_views > 0
    }

    /// Whether an overlay made of views is mounted, rather than only ones of one leaf.
    pub const fn has_overlay_of_views(self) -> bool {
        self.of_views > 0
    }

    /// Whether the topmost open overlay of `tree` is one leaf, which lies over every overlay of views.
    pub fn one_leaf_is_topmost<A: Clone + 'static>(self, tree: &Node<A>) -> bool {
        self.of_one_leaf > 0 && tree.open_overlay_leaf().is_some()
    }

    /// What the topmost open overlay of `tree` makes of the host's text input, looked for only when one of one leaf was
    /// mounted at the last layout.
    pub fn text_input_under_overlay<A: Clone + 'static>(
        self,
        tree: &Node<A>,
    ) -> TextInputUnderOverlay {
        if self.of_one_leaf > 0 {
            tree.text_input_of_topmost_overlay().seen_under_it()
        } else {
            TextInputUnderOverlay::LeftAsItIs
        }
    }

    /// The paths of the open overlays of views in `tree` that lie under the overlay of views at `path`, the lowest
    /// first.
    pub fn paths_of_overlays_of_views_under<A: Clone + 'static>(
        self,
        tree: &Node<A>,
        path: u64,
    ) -> Vec<u64> {
        if self.of_views > 1 {
            tree.paths_of_overlays_of_views_under(path)
        } else {
            Vec::new()
        }
    }

    /// The open overlays of views in `tree`, the topmost last, looked for only when one was mounted at the last layout.
    pub fn open_overlays_of_views<A: Clone + 'static>(self, tree: &Node<A>) -> Vec<&Node<A>> {
        if self.has_overlay_of_views() {
            tree.open_overlays_of_views()
        } else {
            Vec::new()
        }
    }

    /// The open overlays of views in `tree` that have the focus as they open, the topmost last, each by its path with
    /// the control the focus goes to, looked for only when a mounted one may be such.
    pub fn open_overlays_focused_at_start<A: Clone + 'static>(
        self,
        tree: &Node<A>,
    ) -> Vec<(u64, ControlId)> {
        if !self.may_be_focused_at_start {
            return Vec::new();
        }
        tree.open_overlays_of_views()
            .into_iter()
            .filter_map(|overlay| Some((overlay.path(), overlay.focused_at_start()?)))
            .collect()
    }

    /// The open overlays of views in `tree`, the topmost last, when the control `focused` may be in one, which spares
    /// looking through their views while the focus is on the main control or the one focused at start.
    pub fn open_overlays_of_views_that_may_hold<'tree, A: Clone + 'static>(
        self,
        tree: &'tree Node<A>,
        focus: &KeyboardFocus,
        focused: ControlId,
    ) -> Vec<&'tree Node<A>> {
        if focus.may_be_in_an_overlay(focused) {
            self.open_overlays_of_views(tree)
        } else {
            Vec::new()
        }
    }

    /// The views of `tree` that take a pointer or a scroll at `point`: those of the topmost open overlay of views that
    /// has a view there, and the tree's otherwise.
    pub fn views_at<A: Clone + 'static>(self, tree: &Node<A>, point: Point) -> &Node<A> {
        self.open_overlays_of_views(tree)
            .into_iter()
            .rfind(|overlay| overlay.has_view_at(point))
            .unwrap_or(tree)
    }

    /// Visits `tree`, then each of its overlays that is open, the topmost last.
    pub fn visit_tree_and_open<A: Clone + 'static>(
        self,
        tree: &Node<A>,
        visit: &mut impl FnMut(&Node<A>),
    ) {
        visit(tree);
        if self.has_overlay() {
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
        if self.has_overlay() {
            tree.visit_mounted_overlays(visit);
        }
    }
}
