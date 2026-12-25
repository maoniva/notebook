use geometry::Rect;
use reactive_values::revision;

use crate::view_tree::layer::{LayerContent, LayerTotals};
use crate::view_tree::node::layering::NodeLayering;

pub(super) struct LastDrawnLayer {
    covered: Option<Rect>,
    views_came_or_went_at: u64,
    content_number: u64,
    content_number_unchanged: bool,
}

impl NodeLayering {
    pub(super) fn note_layer_drawn(&mut self, own: &mut LayerContent) {
        let Some(last) = &mut self.last_drawn else {
            self.last_drawn = Some(Box::new(LastDrawnLayer {
                covered: own.totals.covered,
                views_came_or_went_at: 0,
                content_number: own.totals.newest_stamp,
                content_number_unchanged: false,
            }));
            return;
        };
        if own.differs_inside(last.covered) {
            last.views_came_or_went_at = revision();
        }
        own.note_stamp(last.views_came_or_went_at);
        own.note_stamp(last.content_number);
        last.covered = own.totals.covered;
        last.content_number_unchanged = last.content_number == own.totals.newest_stamp;
        last.content_number = own.totals.newest_stamp;
    }

    /// What a list's row that adds up to `totals` adds to its layer: no stamp until something in it changed after it was
    /// first drawn. A row is set up as it comes into the drawn area, so its stamps are newer than the layer's others
    /// though nothing drawn before changed.
    pub fn totals_of_row(&mut self, totals: LayerTotals) -> LayerTotals {
        let first = *(self.newest_stamp_first_drawn).get_or_insert(totals.newest_stamp);
        LayerTotals {
            newest_stamp: if totals.newest_stamp > first {
                totals.newest_stamp
            } else {
                0
            },
            ..totals
        }
    }

    pub(super) fn last_covered(&self) -> Option<Rect> {
        self.last_drawn.as_ref().and_then(|last| last.covered)
    }

    pub(super) fn content_number_unchanged(&self) -> bool {
        (self.last_drawn.as_ref()).is_some_and(|last| last.content_number_unchanged)
    }
}
