use std::ops::ControlFlow;

use geometry::Rect;

use crate::describing::{ControlId, ControlState, ControlStates};
use crate::view_tree::node::Node;
use crate::view_tree::node::overlays::NodeOverlay;
use crate::view_tree::view::ViewDescription;

impl<A: Clone + 'static> Node<A> {
    pub(super) fn described_rect(&self, description: &ViewDescription) -> Option<Rect> {
        let rect = Rect::new(self.drawn_place, self.rect.size);
        if description.where_shown {
            rect.overlap(self.last_walk.shown_area)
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

    /// Visits each control that this view and every view inside it describe, but for a list's swiped row, with none of
    /// their words or places worked out, until `visit` breaks off. `visit` is given the control's id and a function
    /// that works out whether it is disabled.
    pub fn visit_described_controls(
        &self,
        visit: &mut impl FnMut(ControlId, &dyn Fn() -> bool) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        if self.is_hidden() {
            return ControlFlow::Continue(());
        }
        if let (Some(description), Some(id)) = (&self.description, self.control_id())
            && self.described_rect(description).is_some()
        {
            visit(id, &|| {
                self.described_states(description)
                    .contains(ControlState::Disabled)
            })?;
        }
        if self.leaf.is_some() {
            for described in self.leaf_descriptions().as_slice() {
                visit(described.id, &|| {
                    described.states.contains(ControlState::Disabled)
                })?;
            }
        }
        for child in &self.children {
            child.visit_described_controls(visit)?;
        }
        ControlFlow::Continue(())
    }

    /// Visits each control that every open overlay describes, as [`Self::visit_described_controls`] does.
    pub fn visit_controls_described_in_overlays(
        &self,
        visit: &mut impl FnMut(ControlId, &dyn Fn() -> bool) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        for child in &self.children {
            child.visit_controls_described_in_overlays(visit)?;
        }
        for open in self.overlays.iter().filter_map(NodeOverlay::open) {
            open.visit_described_controls(visit)?;
            open.visit_controls_described_in_overlays(visit)?;
        }
        ControlFlow::Continue(())
    }
}
