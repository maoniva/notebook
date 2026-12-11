use host_contract::ScrollerName;

use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// Keeps every view mounted now from declaring a layer.
    pub fn declare_no_layers(&mut self) {
        self.layering.declare_none();
        for child in &mut self.children {
            child.declare_no_layers();
        }
    }

    /// Shows the first view named `name` as hovered, whatever the pointer is over, and says whether there is one.
    pub fn show_hovered(&self, name: &str) -> bool {
        let found = self.first_where(&|node| node.name == name);
        if let Some(node) = found {
            node.mark_hovered(true);
        }
        found.is_some()
    }

    /// Shows the first view named `name` as held, with no press on it, and says whether there is one that takes presses.
    pub fn show_held(&self, name: &str) -> bool {
        let held = self
            .first_where(&|node| node.name == name)
            .and_then(|node| node.held);
        if let Some(held) = held {
            held.set(true);
        }
        held.is_some()
    }

    /// Jumps the scroll view that keeps `scroller` to `offset`, kept within its ends, and says whether there is one.
    pub fn scroll_scroller_to(&self, scroller: ScrollerName, offset: f64) -> bool {
        let keeps =
            |node: &Self| (node.scroller.as_ref()).is_some_and(|kept| kept.is_named(scroller));
        let found = self
            .first_where(&keeps)
            .and_then(|node| node.scroller.as_ref());
        if let Some(found) = found {
            found.jump_to(offset);
        }
        found.is_some()
    }

    fn first_where(&self, holds: &impl Fn(&Self) -> bool) -> Option<&Self> {
        if holds(self) {
            return Some(self);
        }
        self.children
            .iter()
            .find_map(|child| child.first_where(holds))
    }
}
