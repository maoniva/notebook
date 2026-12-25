use geometry::Rect;
use reactive_values::revision;

use crate::view_tree::layer::LayerContent;

/// What a layer last drew, to tell in the next frame whether its content number must rise.
pub struct LastDrawnLayer {
    pub covered: Option<Rect>,
    cover_changed_at: u64,
    content_number: u64,
    pub content_number_unchanged: bool,
}

impl LastDrawnLayer {
    /// Notes that `own` is what the layer draws in this frame, raising its newest stamp when a view came or went, or a
    /// leaf drew another part of its content, where a kept image would show it.
    pub fn note(last_drawn: &mut Option<Box<Self>>, own: &mut LayerContent) {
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
        last.covered = own.totals.covered;
        last.content_number_unchanged = last.content_number == own.totals.newest_stamp;
        last.content_number = own.totals.newest_stamp;
    }
}
