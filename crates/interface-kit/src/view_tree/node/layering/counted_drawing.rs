use geometry::{Rect, Vector};

use crate::view_tree::layer::{CoverChange, LayerContent};
use crate::view_tree::node::layering::NodeLayering;
use crate::view_tree::node::view_drawing::ViewDrawing;

impl NodeLayering {
    pub(super) fn drew(&self) -> bool {
        self.drew_in_own_rect || (self.leaf_content.as_ref()).is_some_and(|leaf| leaf.covers())
    }

    #[inline]
    pub(super) fn count_drawing(
        &mut self,
        drawing: &mut ViewDrawing,
        newest_read_stamp: u64,
        own_rect: Rect,
        content: &mut LayerContent,
    ) {
        if self.leaf_content.is_some() || drawing.leaf_content.is_some() {
            self.count_leaf_content(drawing, newest_read_stamp, own_rect, content);
            return;
        }
        content.note_stamp(newest_read_stamp);
        self.count_own_rect(!drawing.items.items().is_empty(), own_rect, content);
    }

    fn count_leaf_content(
        &mut self,
        drawing: &mut ViewDrawing,
        newest_read_stamp: u64,
        own_rect: Rect,
        content: &mut LayerContent,
    ) {
        let said = drawing.leaf_content.take();
        let draws_in_own_rect = !(said.as_ref())
            .map_or(&drawing.items, |said| &said.around_the_leaf)
            .items()
            .is_empty();
        let leaf = self.leaf_content.get_or_insert_default();
        if self.in_drawn_area {
            leaf.take(said);
        }
        let from_layer_s_corner = Vector::new(self.place_in_content.x, self.place_in_content.y);
        leaf.count_in(content, self.in_drawn_area, from_layer_s_corner);
        if !leaf.is_said() {
            content.note_stamp(newest_read_stamp);
        }
        self.count_own_rect(draws_in_own_rect, own_rect, content);
    }

    #[inline]
    fn count_own_rect(&mut self, draws: bool, own_rect: Rect, content: &mut LayerContent) {
        if draws {
            content.cover(own_rect);
        }
        if self.drew_in_own_rect != draws {
            self.drew_in_own_rect = draws;
            content.cover_changes.push(if draws {
                CoverChange::came(own_rect)
            } else {
                CoverChange::went(own_rect)
            });
        }
    }
}
