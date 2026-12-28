use std::rc::Rc;

use geometry::Point;
use host_contract::{EventOutcome, TextCommand};

use crate::describing::ControlId;
use crate::view_tree::leaf::{Leaf, holds_text_input};
use crate::view_tree::leaf_context::{KitRequests, LeafContext};
use crate::view_tree::node::{HostStateSeen, Node};

type OfferToLeaf<'take, A> = dyn FnMut(&Rc<dyn Leaf<A>>, Point) -> bool + 'take;

impl<A: Clone + 'static> Node<A> {
    /// The leaf that describes `focused`, and its place in the app area.
    pub fn focused_leaf(&self, focused: ControlId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if self.holds.only_plain_views {
            return None;
        }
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

    /// Offers a text command to the leaf that describes `focused`, or, when a view describes it, to the leaves inside
    /// that view, as [`Self::offer_to_leaves_inside`] does, and says whether one took it.
    pub fn text_command_taken(
        &self,
        focused: ControlId,
        command: TextCommand,
        requests: &mut KitRequests<A>,
    ) -> bool {
        match self.focused_leaf(focused) {
            Some((leaf, place)) => {
                leaf.text_command(command, &mut LeafContext::new(requests, &leaf, place))
                    == EventOutcome::Handled
            }
            None => self.text_command_taken_inside(focused, command, requests),
        }
    }

    fn text_command_taken_inside(
        &self,
        focused: ControlId,
        command: TextCommand,
        requests: &mut KitRequests<A>,
    ) -> bool {
        self.view_describing(focused).is_some_and(|view| {
            view.offer_to_leaves_inside(&mut |leaf, place| {
                leaf.text_command(command, &mut LeafContext::new(requests, leaf, place))
                    == EventOutcome::Handled
            })
        })
    }

    fn view_describing(&self, focused: ControlId) -> Option<&Self> {
        if self.holds_control(focused) {
            return Some(self);
        }
        self.children
            .iter()
            .find_map(|child| child.view_describing(focused))
    }

    pub(super) fn offer_to_leaves_inside(&self, take: &mut OfferToLeaf<'_, A>) -> bool {
        self.children
            .iter()
            .filter(|child| {
                child.description.is_none() && child.leaf_descriptions().as_slice().is_empty()
            })
            .any(|child| {
                child
                    .leaf
                    .as_ref()
                    .is_some_and(|leaf| take(leaf, child.drawn_place))
                    || child.offer_to_leaves_inside(take)
            })
    }

    /// The leaf that holds its own text input, and its place in the app area.
    pub fn leaf_holding_own_text_input(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if self.holds.only_plain_views {
            return None;
        }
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

    /// The leaf that describes `focused` when it holds a text input document, and its place in the app area.
    pub fn focused_text_input_leaf(&self, focused: ControlId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.focused_leaf(focused)
            .filter(|(leaf, _)| holds_text_input(leaf.as_ref()))
    }

    /// Whether the host's text input is on a leaf of these views while the focus is on `focused`: the leaf that
    /// describes it, or one that holds its own text input inside the view that describes it.
    pub fn has_text_input_while_focus_on(&self, focused: ControlId) -> bool {
        self.focused_text_input_leaf(focused).is_some()
            || self
                .view_describing(focused)
                .is_some_and(|view| view.leaf_holding_own_text_input().is_some())
    }

    /// The leaf of the topmost view under `point` that takes the pointer there, and its place in the app area.
    pub fn leaf_at(&self, point: Point) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.leaf_of_topmost_taker_at(point, Self::takes_pointer_at)
    }

    /// The leaf of the topmost view under `point` that takes the pointer there, passing over the views that follow
    /// the pointer, as a mouse's move without a press does, and its place in the app area.
    pub fn leaf_hovered_at(&self, point: Point) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.leaf_of_topmost_taker_at(point, Self::takes_hover_at)
    }

    /// The leaf of the topmost view under `point` that takes the pointer there, passing over the views that pass
    /// secondary presses, and its place in the app area.
    pub fn leaf_pressed_secondarily_at(&self, point: Point) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.leaf_of_topmost_taker_at(point, Self::takes_secondary_press_at)
    }

    fn leaf_of_topmost_taker_at(
        &self,
        point: Point,
        takes_at: fn(&Self, Point) -> bool,
    ) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(topmost) = self
            .children
            .iter()
            .rev()
            .find(|child| takes_at(child, point))
        {
            return topmost.leaf_of_topmost_taker_at(point, takes_at);
        }
        self.leaf
            .as_ref()
            .map(|leaf| (Rc::clone(leaf), self.drawn_place))
    }

    /// Gives every leaf the host's state, once the host has started the app.
    pub fn follow_host(&self, host_state: &HostStateSeen) {
        if let (Some(leaf), Some(state)) = (&self.leaf, host_state.state()) {
            leaf.follow_host(state);
        }
        for child in &self.children {
            child.follow_host(host_state);
        }
        for overlay in &self.overlays {
            overlay.follow_host(host_state);
        }
    }

    /// Whether a view of this overlay is marked to have the focus as it opens, or may yet be mounted so marked.
    pub const fn may_be_focused_at_start(&self) -> bool {
        self.holds.views_perhaps_focused_at_start
    }

    /// The control that has the keyboard's focus when the app starts, or when this overlay opens: the first that a
    /// view marked to have it describes, in tree order.
    pub fn focused_at_start(&self) -> Option<ControlId> {
        if self.holds.only_plain_views {
            return None;
        }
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
}
