use notebook_model::BlockId;

use crate::PlacedBlock;

/// Where the blocks of one drawn frame were on screen, and how far scrolling had moved the viewport, for finding
/// drift: a block that moved on screen between two frames by other than the scroll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnPlaces {
    places_on_screen: Vec<(BlockId, i64)>,
    scrolled_distance: i64,
}

/// A block that moved on screen between two frames by other than how far scrolling moved the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drift {
    /// The block's place among the blocks of the later frame, from 1 at the top.
    pub block_number: usize,
    /// How far the block moved up on screen, in pixels; negative when it moved down.
    pub moved_up: i64,
    /// How far scrolling moved the viewport towards the end of the notebook, in pixels; negative towards its start.
    pub scrolled: i64,
}

impl Drift {
    /// How many pixels the block moved beyond the scroll.
    #[must_use]
    pub const fn pixels(&self) -> u64 {
        self.moved_up.abs_diff(self.scrolled)
    }
}

impl DrawnPlaces {
    /// The places of the blocks `drawn` in a frame at `viewport_offset`, once scrolling had moved the viewport by
    /// `scrolled_distance`, as [`NotebookView::scrolled_distance`](crate::NotebookView::scrolled_distance) counts it.
    #[must_use]
    pub fn of(drawn: &[PlacedBlock], viewport_offset: u64, scrolled_distance: i64) -> Self {
        Self {
            places_on_screen: drawn
                .iter()
                .map(|placed| {
                    let place = i128::from(placed.block_top) - i128::from(viewport_offset);
                    (placed.block, i64::try_from(place).unwrap_or(i64::MAX))
                })
                .collect(),
            scrolled_distance,
        }
    }

    /// Every block drawn both in `before` and here that moved on screen by other than the scroll between them, top
    /// to bottom.
    #[must_use]
    pub fn drift_since(&self, before: &Self) -> Vec<Drift> {
        let scrolled = self.scrolled_distance - before.scrolled_distance;
        (1..)
            .zip(&self.places_on_screen)
            .filter_map(|(block_number, (block, place))| {
                let (_, place_before) = before
                    .places_on_screen
                    .iter()
                    .find(|(block_before, _)| block_before == block)?;
                let moved_up = place_before - place;
                (moved_up != scrolled).then_some(Drift {
                    block_number,
                    moved_up,
                    scrolled,
                })
            })
            .collect()
    }
}
