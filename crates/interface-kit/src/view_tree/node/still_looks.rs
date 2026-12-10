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

    /// Shows the first view named `name`, if there is one, as hovered, whatever the pointer is over.
    pub fn show_hovered(&self, name: &str) {
        if let Some(node) = self.first_where(&|node| node.name == name) {
            node.hovered.set(true);
        }
    }

    /// Shows the first view named `name`, if there is one that takes presses, as held, with no press on it.
    pub fn show_held(&self, name: &str) {
        if let Some(held) = self
            .first_where(&|node| node.name == name)
            .and_then(|node| node.held)
        {
            held.set(true);
        }
    }

    /// Jumps the scroll view that keeps `scroller`, if there is one, to `offset`, kept within its ends.
    pub fn scroll_scroller_to(&self, scroller: ScrollerName, offset: f64) {
        if let Some(found) = self
            .first_where(&|node| {
                (node.scroller.as_ref()).is_some_and(|kept| kept.is_named(scroller))
            })
            .and_then(|node| node.scroller.as_ref())
        {
            found.jump_to(offset);
        }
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
