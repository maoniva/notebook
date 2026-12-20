use reactive_values::{Derived, GatheredReads, Readable};

use crate::view_tree::node::Node;

/// Whether the view and the views inside it are out of the person's reach, and whether they were when last laid out.
pub struct NodeReach {
    out_of_reach: Option<Derived<bool>>,
    out_of_reach_when_laid_out: bool,
}

impl NodeReach {
    pub const fn new(out_of_reach: Option<Derived<bool>>) -> Self {
        Self {
            out_of_reach,
            out_of_reach_when_laid_out: false,
        }
    }

    pub fn is_out_of_reach(&self) -> bool {
        self.out_of_reach
            .is_some_and(|out_of_reach| out_of_reach.get())
    }

    pub fn gather_reads(&self, reads: &mut GatheredReads) {
        if let Some(out_of_reach) = self.out_of_reach {
            reads.gather(out_of_reach);
        }
    }

    pub fn changed_after(&self, stamp: u64) -> bool {
        self.out_of_reach
            .is_some_and(|out_of_reach| out_of_reach.newest_read_stamp() > stamp)
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn hide_views_of_hovered_row_if_out_of_reach(&mut self) -> bool {
        let out_of_reach = self.reach.is_out_of_reach();
        if out_of_reach && !self.reach.out_of_reach_when_laid_out {
            self.show_views_of_hovered_row(None, false);
        }
        self.reach.out_of_reach_when_laid_out = out_of_reach;
        out_of_reach
    }

    /// Whether the view at `path`, in this view's subtree, lets go of a press held on it: it is disabled, or it or a
    /// view around it is out of reach.
    pub fn view_of_path_lets_go(&self, path: u64) -> bool {
        if self.reach.is_out_of_reach() {
            return self.holds_path(path);
        }
        (self.path == path && !self.is_enabled())
            || self
                .children
                .iter()
                .any(|child| child.view_of_path_lets_go(path))
    }

    fn holds_path(&self, path: u64) -> bool {
        self.path == path || self.children.iter().any(|child| child.holds_path(path))
    }
}
