use geometry::Rect;
use reactive_values::revision;

use crate::view_tree::layer::LayerContent;
use crate::view_tree::node::layering::NodeLayering;

/// What a layer last drew, to tell in the next frame whether its content number must rise.
pub struct LastDrawnLayer {
    covered: Option<Rect>,
    cover_changed_at: u64,
    content_number: u64,
    content_number_unchanged: bool,
}

impl LastDrawnLayer {
    /// Notes that `own` is what the layer draws in this frame, raising its newest stamp when a view came or went, or a
    /// leaf drew another part of its content, where a kept image would show it.
    /// The number never falls, though what raised it leaves the layer.
    fn note(last_drawn: &mut Option<Box<Self>>, own: &mut LayerContent) {
        let Some(last) = last_drawn else {
            *last_drawn = Some(Box::new(Self {
                covered: own.totals.covered,
                cover_changed_at: 0,
                content_number: own.totals.newest_stamp,
                content_number_unchanged: false,
            }));
            return;
        };
        if own.differs_inside(last.covered) {
            last.cover_changed_at = revision();
        }
        own.note_stamp(last.cover_changed_at);
        own.note_stamp(last.content_number);
        last.covered = own.totals.covered;
        last.content_number_unchanged = last.content_number == own.totals.newest_stamp;
        last.content_number = own.totals.newest_stamp;
    }
}

impl NodeLayering {
    pub(super) fn note_layer_drawn(&mut self, own: &mut LayerContent) {
        LastDrawnLayer::note(&mut self.last_drawn, own);
    }

    /// Notes that the root's layer holds `drawn` once this overlay is drawn in it: what the root draws, the overlays
    /// below and this one.
    pub fn note_drawn_in_root_s_layer(&mut self, drawn: &mut LayerContent) {
        LastDrawnLayer::note(&mut self.last_drawn_in_root_s_layer, drawn);
    }

    pub(super) fn last_covered(&self) -> Option<Rect> {
        self.last_drawn.as_ref().and_then(|last| last.covered)
    }

    pub(super) fn content_number_unchanged(&self) -> bool {
        (self.last_drawn.as_ref()).is_some_and(|last| last.content_number_unchanged)
    }
}
