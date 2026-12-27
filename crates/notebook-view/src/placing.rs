use geometry::share_of_the_way;
use notebook_model::{BlockId, NoteId};

use crate::note_view_margins::NoteViewMargins;
use crate::notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, PlacedBlock};

#[derive(Clone, Debug, Default)]
pub struct Placed {
    pub notebook_height: u64,
    pub last_note_view_bottom: u64,
    pub separator_tops: Vec<u64>,
    pub blocks: Vec<PlacedBlock>,
    pub tops_in_note: Vec<(NoteId, u64)>,
    pub note_contents: Vec<NoteContent>,
    pub exact_heights: Vec<(usize, u32)>,
}

/// Where a note view's blocks start in the notebook view, how tall they are together, how tall the note date and the
/// space below it are above them, and how tall the top margin is above that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteContent {
    pub note: NoteId,
    pub top: u64,
    pub blocks_height: u64,
    pub note_date_height: u64,
    pub top_margin: u64,
}

impl NoteContent {
    pub const fn note_date_top(&self) -> u64 {
        self.top - self.note_date_height
    }

    pub const fn note_view_top(&self) -> u64 {
        self.note_date_top() - self.top_margin
    }

    pub const fn bottom(&self) -> u64 {
        self.top + self.blocks_height
    }
}

impl Placed {
    pub fn block(&self, block: BlockId) -> Option<&PlacedBlock> {
        self.blocks.iter().find(|placed| placed.block == block)
    }

    /// The note view of the note `block` is in, when `block` is placed.
    pub fn note_content_of(&self, block: BlockId) -> Option<NoteContent> {
        let index = self
            .blocks
            .iter()
            .position(|placed| placed.block == block)?;
        let (note, _) = self.tops_in_note.get(index)?;
        self.note_content(*note)
    }

    pub fn note_content(&self, note: NoteId) -> Option<NoteContent> {
        self.note_contents
            .iter()
            .find(|content| content.note == note)
            .copied()
    }

    pub fn top_in_note(&self, block: BlockId) -> Option<u64> {
        let index = self
            .blocks
            .iter()
            .position(|placed| placed.block == block)?;
        self.tops_in_note.get(index).map(|(_, top)| *top)
    }

    pub fn below_paper(&self, paper: u64) -> Self {
        Self {
            notebook_height: self.notebook_height + paper,
            last_note_view_bottom: self.last_note_view_bottom + paper,
            separator_tops: self.separator_tops.iter().map(|top| top + paper).collect(),
            blocks: self
                .blocks
                .iter()
                .map(|placed| PlacedBlock {
                    block_top: placed.block_top + paper,
                    ..*placed
                })
                .collect(),
            tops_in_note: self.tops_in_note.clone(),
            note_contents: self
                .note_contents
                .iter()
                .map(|content| NoteContent {
                    top: content.top + paper,
                    ..*content
                })
                .collect(),
            exact_heights: self.exact_heights.clone(),
        }
    }
}

struct NoteGroup<'run> {
    blocks: &'run [LaidOutBlock],
    at_note_start: bool,
    at_note_end: bool,
}

struct NoteViewHeights {
    top_margin: u64,
    blocks_height: u64,
    bottom_margin: u64,
    above_laid_out_blocks: u64,
    found_exact: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldMargins {
    pub note: NoteId,
    pub top_margin: u64,
    pub bottom_margin: u64,
}

impl HeldMargins {
    fn share_of_the_way_to(self, held: Self, share: u32) -> Self {
        Self {
            note: self.note,
            top_margin: share_of_the_way(self.top_margin, held.top_margin, share),
            bottom_margin: share_of_the_way(self.bottom_margin, held.bottom_margin, share),
        }
    }
}

/// How far down its note the first laid out block sits when the run starts inside a note, so that blocks read or let
/// go of above it leave it where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunPlace {
    pub note: NoteId,
    pub height_above_run: u64,
}

pub struct Placing<'view> {
    pub notes: &'view [NoteEntry],
    pub run: &'view LaidOutRun,
    pub run_place: Option<RunPlace>,
    pub held: &'view [HeldMargins],
    pub share_of_held_kept: u32,
    pub margins: NoteViewMargins,
    pub note_date_height: u32,
    pub viewport_height: u32,
    pub room_below_last_note: u32,
    pub room_past_end: u32,
}

impl Placing<'_> {
    pub fn place(&self) -> Placed {
        let mut groups = note_groups(self.run).into_iter().peekable();
        let mut placed = Placed::default();
        let mut note_view_top = 0;
        let mut last_bottom_margin = 0;
        let note_date_height = u64::from(self.note_date_height);
        for (index, note) in self.notes.iter().enumerate() {
            if index > 0 {
                placed.separator_tops.push(note_view_top);
                note_view_top += u64::from(self.margins.separator_height);
            }
            let group = groups.next_if(|group| group.blocks[0].note == note.id);
            let heights = self.note_view_heights(index, group.as_ref());
            if heights.found_exact {
                let height =
                    u32::try_from(note_date_height + heights.blocks_height).unwrap_or(u32::MAX);
                placed.exact_heights.push((index, height));
            }
            let content_top = note_view_top + heights.top_margin + note_date_height;
            placed.note_contents.push(NoteContent {
                note: note.id,
                top: content_top,
                blocks_height: heights.blocks_height,
                note_date_height,
                top_margin: heights.top_margin,
            });
            let mut top_in_note = heights.above_laid_out_blocks;
            for laid_out in group.iter().flat_map(|group| group.blocks) {
                placed.blocks.push(PlacedBlock {
                    block: laid_out.block,
                    block_top: content_top + top_in_note,
                    height: laid_out.height,
                });
                placed.tops_in_note.push((note.id, top_in_note));
                top_in_note += u64::from(laid_out.height);
            }
            note_view_top = content_top + heights.blocks_height + heights.bottom_margin;
            last_bottom_margin = heights.bottom_margin;
        }
        let room_added = u64::from(self.room_below_last_note).saturating_sub(last_bottom_margin);
        placed.last_note_view_bottom = note_view_top;
        placed.notebook_height = note_view_top + room_added + u64::from(self.room_past_end);
        placed
    }

    pub fn margins_now(&self, note: NoteId) -> Option<HeldMargins> {
        let index = self.notes.iter().position(|entry| entry.id == note)?;
        let groups = note_groups(self.run);
        let group = groups.iter().find(|group| group.blocks[0].note == note);
        let heights = self.note_view_heights(index, group);
        Some(HeldMargins {
            note,
            top_margin: heights.top_margin,
            bottom_margin: heights.bottom_margin,
        })
    }

    fn note_view_heights(&self, index: usize, group: Option<&NoteGroup<'_>>) -> NoteViewHeights {
        let note = &self.notes[index];
        let note_date_height = u64::from(self.note_date_height);
        let known_height = u64::from(note.exact_height.unwrap_or(note.estimated_height))
            .saturating_sub(note_date_height);
        let run_place = self
            .run_place
            .filter(|place| place.note == note.id)
            .map(|place| place.height_above_run);
        let (blocks_height, above_laid_out_blocks, found_exact) = group
            .map_or((known_height, 0, false), |group| {
                heights_around(note, group, known_height, run_place)
            });
        let top_margin = u64::from(self.margins.top_margin);
        let bottom_margin = u64::from(self.margins.bottom_margin);
        let room_left = u64::from(self.viewport_height)
            .saturating_sub(top_margin + note_date_height + blocks_height + bottom_margin);
        let more_above = room_left * u64::from(self.margins.room_above_short_note_percent) / 100;
        let margins = HeldMargins {
            note: note.id,
            top_margin: self.margins.spacing.margin(top_margin + more_above),
            bottom_margin: self
                .margins
                .spacing
                .margin(bottom_margin + room_left - more_above),
        };
        let margins = self
            .held
            .iter()
            .find(|held| held.note == note.id)
            .map_or(margins, |held| {
                margins.share_of_the_way_to(*held, self.share_of_held_kept)
            });
        NoteViewHeights {
            top_margin: margins.top_margin,
            blocks_height,
            bottom_margin: margins.bottom_margin,
            above_laid_out_blocks,
            found_exact,
        }
    }
}

fn note_groups(run: &LaidOutRun) -> Vec<NoteGroup<'_>> {
    let slices: Vec<&[LaidOutBlock]> = run
        .blocks
        .chunk_by(|ahead, behind| ahead.note == behind.note)
        .collect();
    let last = slices.len().saturating_sub(1);
    slices
        .into_iter()
        .enumerate()
        .map(|(index, blocks)| NoteGroup {
            blocks,
            at_note_start: index > 0 || run.reaches_start,
            at_note_end: index < last || run.reaches_end,
        })
        .collect()
}

fn heights_around(
    note: &NoteEntry,
    group: &NoteGroup<'_>,
    known_height: u64,
    run_place: Option<u64>,
) -> (u64, u64, bool) {
    let laid_out_height: u64 = group
        .blocks
        .iter()
        .map(|laid_out| u64::from(laid_out.height))
        .sum();
    let whole_note = (group.at_note_start && group.at_note_end)
        || u64::try_from(group.blocks.len()).unwrap_or(u64::MAX) >= note.block_count;
    if whole_note {
        return (laid_out_height, 0, true);
    }
    if let Some(above) = run_place.filter(|_| !group.at_note_start) {
        let blocks_height = if group.at_note_end {
            above + laid_out_height
        } else {
            known_height.max(above + laid_out_height)
        };
        return (blocks_height, above, false);
    }
    let rest = known_height.saturating_sub(laid_out_height);
    let above = match (group.at_note_start, group.at_note_end) {
        (true, _) => 0,
        (false, true) => rest,
        (false, false) => rest / 2,
    };
    (laid_out_height + rest, above, false)
}
