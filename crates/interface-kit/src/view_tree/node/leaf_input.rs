use std::rc::Rc;

use geometry::Point;
use host_contract::HostState;

use crate::describing::ControlId;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::Node;
use crate::view_tree::view::DescribedFocus;

impl<A: Clone + 'static> Node<A> {
    /// The leaf that describes `focused`, and its place in the app area.
    pub fn focused_leaf(&self, focused: ControlId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if let Some(leaf) = &self.leaf
            && self
                .leaf_descriptions()
                .as_slice()
                .iter()
                .any(|description| description.id == focused)
        {
            return Some((Rc::clone(leaf), self.drawn_place));
        }
        self.children
            .iter()
            .find_map(|child| child.focused_leaf(focused))
    }

    /// The leaf that holds its own text input, and its place in the app area.
    pub fn leaf_holding_own_text_input(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if let Some(leaf) = self
            .leaf
            .as_ref()
            .filter(|leaf| leaf.holds_own_text_input())
        {
            return Some((Rc::clone(leaf), self.drawn_place));
        }
        self.children
            .iter()
            .find_map(Self::leaf_holding_own_text_input)
    }

    /// The leaf of the topmost view under `point` that takes the pointer there, and its place in the app area.
    pub fn leaf_at(&self, point: Point) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(topmost) = self
            .children
            .iter()
            .rev()
            .find(|child| child.takes_pointer_at(point))
        {
            return topmost.leaf_at(point);
        }
        self.leaf
            .as_ref()
            .map(|leaf| (Rc::clone(leaf), self.drawn_place))
    }

    /// Gives every leaf the host's state.
    pub fn follow_host(&self, state: &HostState) {
        if let Some(leaf) = &self.leaf {
            leaf.follow_host(state);
        }
        for child in &self.children {
            child.follow_host(state);
        }
        for mounted in self.overlays.iter().filter_map(super::NodeOverlay::mounted) {
            mounted.follow_host(state);
        }
    }

    /// The control that has the keyboard's focus when the app starts: the first that a view marked to have it
    /// describes, in tree order.
    pub fn focused_at_start(&self) -> Option<ControlId> {
        if self.focused_at_start {
            let own = self.control_id().or_else(|| {
                self.leaf_descriptions()
                    .as_slice()
                    .first()
                    .map(|description| description.id)
            });
            if own.is_some() {
                return own;
            }
        }
        self.children.iter().find_map(Self::focused_at_start)
    }

    /// Whether `control` is described by a view marked to be described focused only while the window has the
    /// keyboard's focus, itself or through its leaf.
    pub fn described_focused_with_window(&self, control: ControlId) -> bool {
        let describes_control =
            || self.control_id() == Some(control) || self.leaf_descriptions().describes(control);
        (self.described_focus == DescribedFocus::WithTheWindow && describes_control())
            || self
                .children
                .iter()
                .any(|child| child.described_focused_with_window(control))
    }
}
