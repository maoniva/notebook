use std::collections::HashSet;

use geometry::whole_pixels_difference;
use notebook_model::{BlockId, NoteId};

use crate::notebook_view::{LaidOutBlock, LaidOutRun, NotebookView};
use crate::placing::RunPlace;
use crate::view_places::Anchoring;

/// A place in the notebook view as the note heights estimate it: the block that the estimate puts there, named by its
/// order in its note, and where the estimate puts that block's top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EstimatedPlace {
    /// The note.
    pub note: NoteId,
    /// How many of the note's blocks come before the block.
    pub order: u64,
    /// How far the block's top is from the top of the note's first block, in whole pixels.
    pub top_in_note: u64,
    /// How far the block's top is from the top of the notebook view, in whole pixels: below the place asked for when
    /// that place is in the note view's top margin or on its note date.
    pub block_top: u64,
}

/// Where a block that is no longer laid out last sat in its note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceLeftBehind {
    pub note: NoteId,
    pub top_in_note: u64,
}

impl NotebookView {
    /// Replaces the laid out blocks. The viewport anchor keeps its block where it was on screen, if that block is
    /// still laid out, unless an edit changed its note since the last run and its margins followed, as the notebook
    /// view's description says.
    ///
    /// A note whose every block is in the run has its exact note height from then on, even after its blocks leave
    /// the run. When the run starts inside a note, blocks laid out or let go of above a block that stays leave that
    /// block where it was in its note. When the run comes to the start of that note and the block can no longer stay,
    /// because the blocks above it turned out taller or shorter than the estimate left room for, the note's estimated
    /// height changes by as much as the block moves, so the notebook height changes by that much too.
    pub fn set_laid_out_run(&mut self, run: LaidOutRun) {
        if run == self.run && self.notes_changed_since_run.is_empty() {
            return;
        }
        self.remember_places_left_behind(&run);
        self.run_place = self.run_place_kept(&run);
        self.run = run;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
        self.notes_changed_since_run.clear();
    }

    /// Replaces the laid out blocks with a run read at a place far from those laid out before, so that `block`'s top
    /// is `top_in_note` below the top of its note's first block, as [`Self::estimated_place`] gave it. That holds
    /// when the run starts inside `block`'s note; otherwise the blocks before `block` place it. The viewport offset
    /// stays.
    ///
    /// A block of the run's first note that was laid out before, and let go of since, goes back where it was in its
    /// note instead, unless its note changed since, so that a place read again shows its blocks where they were.
    pub fn set_laid_out_run_at(&mut self, run: LaidOutRun, block: BlockId, top_in_note: u64) {
        let first_group = first_group(&run);
        let remembered = first_group.iter().find_map(|laid_out| {
            let place = self.places_left_behind.get(&laid_out.block)?;
            Some((laid_out.block, place.top_in_note))
        });
        self.remember_places_left_behind(&run);
        let (block, top_in_note) = remembered.unwrap_or((block, top_in_note));
        let height_before = first_group
            .iter()
            .position(|laid_out| laid_out.block == block)
            .map(|index| height_of(&first_group[..index]));
        self.run_place = height_before
            .filter(|_| !run.reaches_start)
            .zip(first_group.first())
            .map(|(height_before, first)| RunPlace {
                note: first.note,
                height_above_run: top_in_note.saturating_sub(height_before),
            });
        self.run = run;
        self.place_again(Anchoring::KeepViewportOffset);
        self.notes_changed_since_run.clear();
    }

    /// The place `notebook_y` pixels from the top of the notebook view, as the note heights estimate it: in the
    /// last note view that starts at or above it, the block whose share of the blocks' height, each block taking an
    /// equal share, holds it. `None` when the view holds no note.
    #[must_use]
    pub fn estimated_place(&self, notebook_y: u64) -> Option<EstimatedPlace> {
        let index = self
            .notes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, entry)| {
                let top = self.note_view_top(entry.id)?;
                (top <= notebook_y || index == 0).then_some(index)
            })?;
        let entry = self.notes[index];
        let content = self.placed.note_contents.get(index).copied()?;
        let block_count = entry.block_count.max(1);
        let blocks_height = content.blocks_height.max(1);
        let y_in_note = notebook_y.saturating_sub(content.top);
        let order = (u128::from(y_in_note) * u128::from(block_count) / u128::from(blocks_height))
            .min(u128::from(block_count - 1));
        let top_in_note = order * u128::from(blocks_height) / u128::from(block_count);
        let top_in_note = u64::try_from(top_in_note).unwrap_or(u64::MAX);
        Some(EstimatedPlace {
            note: entry.id,
            order: u64::try_from(order).unwrap_or(u64::MAX),
            top_in_note,
            block_top: content.top + top_in_note,
        })
    }

    pub(crate) fn remember_places_left_behind(&mut self, run: &LaidOutRun) {
        let staying: HashSet<BlockId> = run.blocks.iter().map(|laid_out| laid_out.block).collect();
        let placed = &self.placed_without_paper;
        for (placed_block, &(note, top_in_note)) in placed.blocks.iter().zip(&placed.tops_in_note) {
            if !staying.contains(&placed_block.block) {
                self.places_left_behind
                    .insert(placed_block.block, PlaceLeftBehind { note, top_in_note });
            }
        }
        for laid_out in &run.blocks {
            self.places_left_behind.remove(&laid_out.block);
        }
    }

    pub(crate) fn run_place_kept(&mut self, run: &LaidOutRun) -> Option<RunPlace> {
        let (group_index, group, index, top_before) = run
            .blocks
            .chunk_by(|ahead, behind| ahead.note == behind.note)
            .enumerate()
            .find_map(|(group_index, group)| {
                group.iter().enumerate().find_map(|(index, laid_out)| {
                    let top_before = self.placed_without_paper.top_in_note(laid_out.block)?;
                    Some((group_index, group, index, top_before))
                })
            })?;
        let note = group[index].note;
        let at_note_start = group_index > 0 || run.reaches_start;
        let height_before = height_of(&group[..index]);
        let top_now = if at_note_start {
            height_before
        } else {
            top_before.max(height_before)
        };
        let moved = whole_pixels_difference(top_now, top_before);
        if let Some(entry) = self
            .notes
            .iter_mut()
            .find(|entry| entry.id == note && entry.exact_height.is_none())
        {
            let estimate = i64::from(entry.estimated_height)
                .saturating_add(moved)
                .max(0);
            entry.estimated_height = u32::try_from(estimate).unwrap_or(u32::MAX);
        }
        (!at_note_start).then_some(RunPlace {
            note,
            height_above_run: top_now - height_before,
        })
    }
}

fn first_group(run: &LaidOutRun) -> &[LaidOutBlock] {
    run.blocks
        .chunk_by(|ahead, behind| ahead.note == behind.note)
        .next()
        .unwrap_or(&[])
}

fn height_of(blocks: &[LaidOutBlock]) -> u64 {
    blocks
        .iter()
        .map(|laid_out| u64::from(laid_out.height))
        .sum()
}
