use geometry::{Rect, Vector};
use reactive_values::revision;

use crate::view_tree::layer::{CoverChange, LayerContent};
use crate::view_tree::node::Node;
use crate::view_tree::node::view_drawing::{SaidLeafContent, ViewDrawing};

/// What a view keeps of what its leaf says of its drawing, from the first time it says anything.
#[derive(Default)]
pub struct LastLeafContent {
    said: Option<Box<SaidLeafContent>>,
    changed_at: u64,
    covered: Option<Rect>,
}

impl LastLeafContent {
    /// Takes what the leaf `said` as it drew in this frame, or that it said nothing.
    pub fn take(&mut self, said: Option<Box<SaidLeafContent>>) {
        let same_content = match (&self.said, &said) {
            (Some(before), Some(now)) => now.is_the_content_of(before),
            (None, None) => true,
            _ => false,
        };
        if !same_content {
            self.changed_at = revision();
        }
        self.said = said;
    }

    /// Whether the leaf said what it covers when it last drew.
    pub const fn is_said(&self) -> bool {
        self.said.is_some()
    }

    /// Whether what the leaf said it covers was part of its layer in the last frame counted.
    pub const fn covers(&self) -> bool {
        self.covered.is_some()
    }

    /// Adds what the leaf said to `content`, its layer's, where the leaf's corner lies `from_layer_s_corner`. It covers
    /// nothing unless it `draws` in this frame.
    pub fn count_in(
        &mut self,
        content: &mut LayerContent,
        draws: bool,
        from_layer_s_corner: Vector,
    ) {
        content.note_stamp(self.changed_at);
        let covered = (self.said.as_ref())
            .filter(|_| draws)
            .map(|said| said.drawn.covered)
            .filter(|covered| covered.size.width > 0.0 && covered.size.height > 0.0)
            .map(|covered| covered.moved_by(from_layer_s_corner));
        if let Some(covered) = covered {
            content.cover(covered);
        }
        if covered != self.covered {
            content.cover_changes.push(CoverChange {
                before: self.covered,
                now: covered,
            });
            self.covered = covered;
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn check_nothing_lies_around_a_moved_content(&self, drawing: &ViewDrawing) {
        let draws_around_the_leaf = (drawing.leaf_content.as_ref())
            .is_some_and(|said| !said.around_the_leaf.items().is_empty());
        debug_assert!(
            !(draws_around_the_leaf && self.layering.group_numbers_now.moves_content()),
            "the view `{}` draws around a leaf whose content is moved from it: give the look to a view around it",
            self.name
        );
    }
}
