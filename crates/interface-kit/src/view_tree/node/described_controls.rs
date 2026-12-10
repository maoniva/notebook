use geometry::Rect;

use crate::describing::{ControlState, ControlStates, DescribedControls};
use crate::view_tree::node::Node;
use crate::view_tree::node::overlays::NodeOverlay;
use crate::view_tree::view::ViewDescription;

impl<A: Clone + 'static> Node<A> {
    pub(super) fn described_rect(&self, description: &ViewDescription) -> Option<Rect> {
        let rect = Rect::new(self.drawn_place, self.rect.size);
        if description.where_shown {
            rect.overlap(self.shown_area)
        } else {
            Some(rect)
        }
    }

    pub(super) fn described_states(&self, description: &ViewDescription) -> ControlStates {
        description
            .states_from
            .as_ref()
            .map_or(description.states, |states| {
                states().union(description.states)
            })
            .with_if(ControlState::Disabled, !self.is_enabled())
    }

    /// Adds the controls that this view and every view inside it describe, but for a list's swiped row, with none of
    /// their words or places worked out.
    pub fn gather_described_controls(&self, described: &mut DescribedControls) {
        if self.is_hidden() {
            return;
        }
        if let (Some(description), Some(id)) = (&self.description, self.control_id())
            && self.described_rect(description).is_some()
        {
            let disabled = self
                .described_states(description)
                .contains(ControlState::Disabled);
            described.push(id, disabled);
        }
        if self.leaf.is_some() {
            described.push_all_of(&self.leaf_descriptions());
        }
        for child in &self.children {
            child.gather_described_controls(described);
        }
    }

    /// Adds the controls that every open overlay describes, after the tree's own.
    pub fn gather_controls_described_in_overlays(&self, described: &mut DescribedControls) {
        for child in &self.children {
            child.gather_controls_described_in_overlays(described);
        }
        for open in self.overlays.iter().filter_map(NodeOverlay::open) {
            open.gather_described_controls(described);
        }
    }
}
