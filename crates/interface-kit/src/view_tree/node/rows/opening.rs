use geometry::Size;

use super::NodeList;
use crate::view_tree::node::scrolling::NodeScroller;

impl<A> NodeList<A> {
    /// Puts the list, as it first shows, at `offset`, where it was left, or with its marked row in the middle between
    /// its rooms when that leaves the row not wholly in view, at once: a reveal of the marked row asked before then is
    /// done.
    pub fn open_at(&self, offset: f64, scroller: &NodeScroller, region: Size) {
        scroller.jump_to(offset);
        let marked = self.marked();
        let Some(index) = marked.and_then(|marked| self.parts.source.index_of(marked)) else {
            return;
        };
        if self.offset_revealing(index, scroller, region).is_some() {
            scroller.jump_to(self.offset_centring(index, scroller, region));
        }
        let revealed = self.parts.revealed.as_ref().and_then(|revealed| revealed());
        if revealed.map(|revealed| revealed.key) == marked {
            self.last_revealed.set(revealed);
        }
    }

    fn offset_centring(&self, index: usize, scroller: &NodeScroller, region: Size) -> f64 {
        let sizes = self.parts.sizes.sizes();
        let row_middle = sizes.row_top(index) + f64::from(sizes.row_height) / 2.0;
        let band_bottom = scroller.region_length(region) - sizes.room_below;
        (row_middle - f64::from(sizes.room_above + band_bottom) / 2.0).round()
    }
}
