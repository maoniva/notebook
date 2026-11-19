use notebook_model::BlockId;

use crate::notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NoteViewMargins, PlacedBlock};

const ROOM_ABOVE_SHORT_NOTE: (u64, u64) = (2, 5);

#[derive(Clone, Debug, Default)]
pub struct Placed {
    pub notebook_height: u64,
    pub separator_tops: Vec<u64>,
    pub blocks: Vec<PlacedBlock>,
    pub exact_heights: Vec<(usize, u32)>,
}

impl Placed {
    pub fn block(&self, block: BlockId) -> Option<&PlacedBlock> {
        self.blocks.iter().find(|placed| placed.block == block)
    }

    pub fn below_paper(&self, paper: u64) -> Self {
        Self {
            notebook_height: self.notebook_height + paper,
            separator_tops: self.separator_tops.iter().map(|top| top + paper).collect(),
            blocks: self
                .blocks
                .iter()
                .map(|placed| PlacedBlock {
                    block_top: placed.block_top + paper,
                    ..*placed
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
    note_height: u64,
    bottom_margin: u64,
    above_laid_out_blocks: u64,
    found_exact: bool,
}

pub fn place(
    notes: &[NoteEntry],
    run: &LaidOutRun,
    margins: NoteViewMargins,
    viewport_height: u32,
) -> Placed {
    let mut groups = note_groups(run).into_iter().peekable();
    let mut placed = Placed::default();
    let mut note_view_top = 0;
    for (index, note) in notes.iter().enumerate() {
        if index > 0 {
            placed.separator_tops.push(note_view_top);
            note_view_top += u64::from(margins.separator_height);
        }
        let group = groups.next_if(|group| group.blocks[0].note == note.id);
        let heights = note_view_heights(note, group.as_ref(), margins, viewport_height);
        if heights.found_exact {
            let height = u32::try_from(heights.note_height).unwrap_or(u32::MAX);
            placed.exact_heights.push((index, height));
        }
        let mut block_top = note_view_top + heights.top_margin + heights.above_laid_out_blocks;
        for laid_out in group.iter().flat_map(|group| group.blocks) {
            placed.blocks.push(PlacedBlock {
                block: laid_out.block,
                block_top,
                height: laid_out.height,
            });
            block_top += u64::from(laid_out.height);
        }
        note_view_top += heights.top_margin + heights.note_height + heights.bottom_margin;
    }
    placed.notebook_height = note_view_top;
    placed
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

fn note_view_heights(
    note: &NoteEntry,
    group: Option<&NoteGroup<'_>>,
    margins: NoteViewMargins,
    viewport_height: u32,
) -> NoteViewHeights {
    let known_height = u64::from(note.exact_height.unwrap_or(note.estimated_height));
    let (note_height, above_laid_out_blocks, found_exact) = group
        .map_or((known_height, 0, false), |group| {
            heights_around(note, group, known_height)
        });
    let top_margin = u64::from(margins.top_margin);
    let bottom_margin = u64::from(margins.bottom_margin);
    let room_left =
        u64::from(viewport_height).saturating_sub(top_margin + note_height + bottom_margin);
    let more_above = room_left * ROOM_ABOVE_SHORT_NOTE.0 / ROOM_ABOVE_SHORT_NOTE.1;
    NoteViewHeights {
        top_margin: top_margin + more_above,
        note_height,
        bottom_margin: bottom_margin + room_left - more_above,
        above_laid_out_blocks,
        found_exact,
    }
}

fn heights_around(note: &NoteEntry, group: &NoteGroup<'_>, known_height: u64) -> (u64, u64, bool) {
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
    let rest = known_height.saturating_sub(laid_out_height);
    let above = match (group.at_note_start, group.at_note_end) {
        (true, _) => 0,
        (false, true) => rest,
        (false, false) => rest / 2,
    };
    (laid_out_height + rest, above, false)
}
