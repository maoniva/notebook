use notebook_model::{BlockId, NoteId};

use crate::placing::{Placed, place};

/// The margins of a note view and the note separator between two note views, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteViewMargins {
    /// The top margin of a note view at least as tall as the viewport.
    pub top_margin: u32,
    /// The bottom margin of a note view at least as tall as the viewport.
    pub bottom_margin: u32,
    /// The height of the note separator between two note views.
    pub separator_height: u32,
}

/// One note, as the notebook view needs it before any of its blocks is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteEntry {
    /// The note.
    pub id: NoteId,
    /// How many blocks it holds.
    pub block_count: u64,
    /// Its exact note height, when it is known: saved in this text layout environment, or found by laying out
    /// every block of the note.
    pub exact_height: Option<u32>,
    /// Its note height as estimated, used when nothing better is known.
    pub estimated_height: u32,
}

/// A block whose height is known because it is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LaidOutBlock {
    /// The note it is in.
    pub note: NoteId,
    /// The block.
    pub block: BlockId,
    /// Its height as laid out, in whole pixels.
    pub height: u32,
}

/// Blocks next to each other in notebook order, each laid out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LaidOutRun {
    /// The blocks, in notebook order, crossing from note to note.
    pub blocks: Vec<LaidOutBlock>,
    /// Whether the first block is the first of the notebook.
    pub reaches_start: bool,
    /// Whether the last block is the last of the notebook.
    pub reaches_end: bool,
}

/// A block, and how far its top sits below the top of the viewport. Negative when the block starts above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewportAnchor {
    /// The block.
    pub block: BlockId,
    /// How far the block's top sits below the top of the viewport, in whole pixels.
    pub distance_below_viewport_top: i64,
}

/// A laid out block and where it sits in the notebook view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlacedBlock {
    /// The block.
    pub block: BlockId,
    /// How far its top is from the top of the notebook view, in whole pixels.
    pub block_top: u64,
    /// Its height as laid out.
    pub height: u32,
}

/// A notebook view: its note views, the laid out blocks in them, and the viewport over them.
///
/// It opens with the viewport offset at 0. The viewport anchor is always a laid out block when any is laid out.
#[derive(Clone, Debug)]
pub struct NotebookView {
    notes: Vec<NoteEntry>,
    margins: NoteViewMargins,
    viewport_height: u32,
    run: LaidOutRun,
    placed: Placed,
    viewport_offset: u64,
    anchor: Option<ViewportAnchor>,
}

impl NotebookView {
    /// A notebook view of `notes`, in notebook order, with no block laid out, under a viewport `viewport_height`
    /// pixels tall.
    #[must_use]
    pub fn new(notes: Vec<NoteEntry>, margins: NoteViewMargins, viewport_height: u32) -> Self {
        let mut view = Self {
            notes,
            margins,
            viewport_height,
            run: LaidOutRun::default(),
            placed: Placed::default(),
            viewport_offset: 0,
            anchor: None,
        };
        view.place_again();
        view
    }

    /// Replaces the laid out blocks. The viewport anchor keeps its block where it was on screen, if that block is
    /// still laid out.
    ///
    /// A note whose every block is in the run has its exact note height from then on, even after its blocks leave
    /// the run.
    pub fn set_laid_out_run(&mut self, run: LaidOutRun) {
        self.run = run;
        self.place_again();
    }

    /// Changes the height of the viewport, keeping the viewport anchor.
    pub fn set_viewport_height(&mut self, viewport_height: u32) {
        self.viewport_height = viewport_height;
        self.place_again();
    }

    /// Moves the viewport so that the anchor's block sits where the anchor says, as far as the notebook view's ends
    /// allow.
    pub fn set_viewport_anchor(&mut self, anchor: ViewportAnchor) {
        self.anchor = Some(anchor);
        self.place_again();
    }

    /// Moves the viewport offset by `pixels`, towards the end when positive, and stops at either end.
    pub fn scroll_by(&mut self, pixels: i64) {
        let moved = self.viewport_offset.saturating_add_signed(pixels);
        self.move_viewport_to(moved);
    }

    /// Moves the viewport offset to `viewport_offset`, or to the end when that lies past it.
    pub fn scroll_to(&mut self, viewport_offset: u64) {
        self.move_viewport_to(viewport_offset);
    }

    /// Moves the viewport to the end of the notebook view.
    pub fn scroll_to_end(&mut self) {
        self.move_viewport_to(u64::MAX);
    }

    /// How far the top of the viewport is from the top of the notebook view.
    #[must_use]
    pub const fn viewport_offset(&self) -> u64 {
        self.viewport_offset
    }

    /// The height of the viewport.
    #[must_use]
    pub const fn viewport_height(&self) -> u32 {
        self.viewport_height
    }

    /// The viewport anchor, or `None` when no block is laid out.
    #[must_use]
    pub const fn viewport_anchor(&self) -> Option<ViewportAnchor> {
        self.anchor
    }

    /// The height of the whole notebook view: every note view and note separator.
    #[must_use]
    pub const fn notebook_height(&self) -> u64 {
        self.placed.notebook_height
    }

    /// The notes, in notebook order, with every exact note height known so far.
    #[must_use]
    pub fn notes(&self) -> &[NoteEntry] {
        &self.notes
    }

    /// The top of each note separator, in notebook order.
    #[must_use]
    pub fn note_separators(&self) -> &[u64] {
        &self.placed.separator_tops
    }

    /// Every laid out block, in notebook order, with its block top.
    #[must_use]
    pub fn laid_out_blocks(&self) -> &[PlacedBlock] {
        &self.placed.blocks
    }

    /// The laid out blocks that the viewport shows some of, in notebook order.
    #[must_use]
    pub fn blocks_in_viewport(&self) -> Vec<PlacedBlock> {
        let viewport_bottom = self.viewport_bottom();
        self.placed
            .blocks
            .iter()
            .filter(|placed| {
                placed.block_top + u64::from(placed.height) > self.viewport_offset
                    && placed.block_top < viewport_bottom
            })
            .copied()
            .collect()
    }

    /// How far the bottom of the viewport is from the top of the notebook view.
    #[must_use]
    pub fn viewport_bottom(&self) -> u64 {
        self.viewport_offset + u64::from(self.viewport_height)
    }

    fn largest_viewport_offset(&self) -> u64 {
        self.placed
            .notebook_height
            .saturating_sub(u64::from(self.viewport_height))
    }

    fn place_again(&mut self) {
        self.placed = place(&self.notes, &self.run, self.margins, self.viewport_height);
        for (index, height) in &self.placed.exact_heights {
            self.notes[*index].exact_height = Some(*height);
        }
        let anchored_offset = self.anchor.and_then(|anchor| {
            let placed = self.placed.block(anchor.block)?;
            Some(
                placed
                    .block_top
                    .saturating_add_signed(-anchor.distance_below_viewport_top),
            )
        });
        self.move_viewport_to(anchored_offset.unwrap_or(self.viewport_offset));
    }

    fn move_viewport_to(&mut self, viewport_offset: u64) {
        self.viewport_offset = viewport_offset.min(self.largest_viewport_offset());
        self.anchor = self.anchor_at_viewport_top();
    }

    fn anchor_at_viewport_top(&self) -> Option<ViewportAnchor> {
        let blocks = &self.placed.blocks;
        let at_top = blocks
            .iter()
            .find(|placed| placed.block_top + u64::from(placed.height) > self.viewport_offset)
            .or_else(|| blocks.last())?;
        Some(ViewportAnchor {
            block: at_top.block,
            distance_below_viewport_top: signed_difference(at_top.block_top, self.viewport_offset),
        })
    }
}

fn signed_difference(minuend: u64, subtrahend: u64) -> i64 {
    if minuend >= subtrahend {
        i64::try_from(minuend - subtrahend).unwrap_or(i64::MAX)
    } else {
        i64::try_from(subtrahend - minuend).map_or(i64::MIN, |difference| -difference)
    }
}
