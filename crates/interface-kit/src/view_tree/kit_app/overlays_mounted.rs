use crate::view_tree::node::Node;

/// Which overlays the last layout mounted, so that a walk of the views looks for one only when there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlaysMounted {
    any: bool,
    any_of_views: bool,
}

impl OverlaysMounted {
    /// Notes that `overlay` is mounted.
    pub const fn note<A: Clone + 'static>(&mut self, overlay: &Node<A>) {
        self.any = true;
        self.any_of_views |= !overlay.is_one_leaf();
    }

    /// Whether an overlay made of views is mounted, rather than only ones of one leaf.
    pub const fn has_one_of_views(self) -> bool {
        self.any_of_views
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
