use std::ops::Range;

use crate::notebook_view::{NotebookView, PlacedBlock};
use crate::placing::NoteContent;

#[derive(Clone, Copy)]
enum Reach {
    AcrossTheEdge(u64),
    ToTheNextPart(u64),
    NoPartBeyond,
}

impl Reach {
    fn nearer(self, other: Self, nearest: fn(u64, u64) -> u64) -> Self {
        match (self, other) {
            (across @ Self::AcrossTheEdge(_), _) | (_, across @ Self::AcrossTheEdge(_)) => across,
            (Self::ToTheNextPart(one), Self::ToTheNextPart(another)) => {
                Self::ToTheNextPart(nearest(one, another))
            }
            (to_the_next, Self::NoPartBeyond) | (Self::NoPartBeyond, to_the_next) => to_the_next,
        }
    }
}

fn reach_above<P>(parts: &[P], place: impl Fn(&P) -> Range<u64>, viewport_offset: u64) -> Reach {
    let first_below = parts.partition_point(|part| place(part).end <= viewport_offset);
    if let Some(part) = parts.get(first_below)
        && place(part).start < viewport_offset
    {
        return Reach::AcrossTheEdge(place(part).start);
    }
    (first_below.checked_sub(1)).map_or(Reach::NoPartBeyond, |above| {
        Reach::ToTheNextPart(place(&parts[above]).end)
    })
}

fn reach_below<P>(parts: &[P], place: impl Fn(&P) -> Range<u64>, shown_down_to: u64) -> Reach {
    let first_below = parts.partition_point(|part| place(part).start < shown_down_to);
    if let Some(above) = first_below.checked_sub(1)
        && place(&parts[above]).end > shown_down_to
    {
        return Reach::AcrossTheEdge(place(&parts[above]).end);
    }
    (parts.get(first_below)).map_or(Reach::NoPartBeyond, |part| {
        Reach::ToTheNextPart(place(part).start)
    })
}

impl NotebookView {
    /// The stretch of the notebook view that holds the viewport and the whole of each laid out block, note separator
    /// and note date the viewport shows some of. Where an end of the viewport lies on none of them, the stretch goes on
    /// to the next one, or to the notebook view's end when there is none, at most a viewport height past the viewport.
    ///
    /// A note separator on the viewport's bottom edge counts as shown, as a host's scroller shows it a
    /// fraction of a pixel further.
    ///
    /// So it stays while the viewport scrolls with no other of them coming into it or leaving it.
    #[must_use]
    pub fn stretch_of_whole_parts(&self) -> Range<u64> {
        let (top, bottom) = (self.viewport_offset(), self.viewport_bottom());
        let height = u64::from(self.viewport_height());
        let farthest = top.saturating_sub(height)..bottom + height;
        let block_place = |placed: &PlacedBlock| placed.block_top..placed.bottom();
        let separator_place =
            |separator_top: &u64| *separator_top..separator_top + self.separator_height();
        let note_date_place = |content: &NoteContent| content.note_date_top()..content.top;
        let blocks = self.laid_out_blocks();
        let separators = self.note_separators();
        let note_dates = self.contents_below_note_dates();
        let above = reach_above(blocks, block_place, top)
            .nearer(reach_above(separators, separator_place, top), u64::max)
            .nearer(reach_above(note_dates, note_date_place, top), u64::max);
        let below = reach_below(blocks, block_place, bottom)
            .nearer(
                reach_below(separators, separator_place, self.separators_show_down_to()),
                u64::min,
            )
            .nearer(reach_below(note_dates, note_date_place, bottom), u64::min);
        let start = match above {
            Reach::AcrossTheEdge(start) => start,
            Reach::ToTheNextPart(start) => start.max(farthest.start),
            Reach::NoPartBeyond => farthest.start,
        };
        let end = match below {
            Reach::AcrossTheEdge(end) => end,
            Reach::ToTheNextPart(end) => end.min(farthest.end),
            Reach::NoPartBeyond => self.notebook_height().clamp(bottom, farthest.end),
        };
        start..end
    }

    /// The stretch of the notebook view whose blocks are all laid out, with every note separator and note date in it at
    /// its place: from the first laid out block to the last, or from the notebook view's start and to its end, or the
    /// viewport's bottom where that lies further down, where no block is left there. `None` when no block is laid out.
    #[must_use]
    pub fn laid_out_stretch(&self) -> Option<Range<u64>> {
        let blocks = self.laid_out_blocks();
        let (first, last) = (blocks.first()?, blocks.last()?);
        let start = if self.run.reaches_start {
            0
        } else {
            first.block_top
        };
        let end = if self.run.reaches_end {
            self.notebook_height().max(self.viewport_bottom())
        } else {
            last.bottom()
        };
        Some(start..end)
    }

    /// The laid out blocks that lie in `stretch` with some of themselves, in notebook order.
    #[must_use]
    pub fn blocks_in(&self, stretch: &Range<u64>) -> &[PlacedBlock] {
        let blocks = self.laid_out_blocks();
        let first = blocks.partition_point(|placed| placed.bottom() <= stretch.start);
        let end = blocks.partition_point(|placed| placed.block_top < stretch.end);
        &blocks[first..end.max(first)]
    }

    /// The top of each note separator that lies in `stretch` with some of itself, in notebook order.
    #[must_use]
    pub fn note_separators_in(&self, stretch: &Range<u64>) -> &[u64] {
        let separators = self.note_separators();
        let first =
            separators.partition_point(|top| top + self.separator_height() <= stretch.start);
        let end = separators.partition_point(|top| *top < stretch.end);
        &separators[first..end.max(first)]
    }

    fn separators_show_down_to(&self) -> u64 {
        self.viewport_bottom() + 1
    }

    pub(crate) fn separator_height(&self) -> u64 {
        u64::from(self.margins.separator_height)
    }
}
