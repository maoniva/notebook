use notebook_model::{BlockId, NoteId};

use std::collections::HashMap;

use crate::far_places::PlaceLeftBehind;
use crate::placing::{HeldMargins, Placed, Placing, RunPlace};

/// The margins of a note view and the note separator between two note views, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteViewMargins {
    /// The top margin of a note view at least as tall as the viewport.
    pub top_margin: u32,
    /// The bottom margin of a note view at least as tall as the viewport.
    pub bottom_margin: u32,
    /// The height of the note separator between two note views.
    pub separator_height: u32,
    /// The share of the room a note view shorter than the viewport has left, in percent, that goes into its top
    /// margin. The rest goes into its bottom margin.
    pub room_above_short_note_percent: u32,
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

impl PlacedBlock {
    /// How far its bottom is from the top of the notebook view, in whole pixels.
    #[must_use]
    pub fn bottom(&self) -> u64 {
        self.block_top + u64::from(self.height)
    }

    /// Whether the notebook y `notebook_y` is on the block, from its top to just above its bottom.
    #[must_use]
    pub fn holds(&self, notebook_y: u64) -> bool {
        (self.block_top..self.bottom()).contains(&notebook_y)
    }
}

/// A notebook view: its note views, the laid out blocks in them, and the viewport over them.
///
/// It opens with the viewport offset at 0. The viewport anchor is always a laid out block when any is laid out.
///
/// When heights change above the viewport, the viewport anchor's block keeps its place on screen, if it is on screen;
/// otherwise the viewport offset stays. When keeping the anchor would need a viewport offset below 0, because the
/// blocks above turned out shorter than their estimate, the difference is left as blank paper above the first note,
/// and the viewport offset is 0. The paper is put right as scrolling takes it off screen, and scrolling never moves the
/// viewport above it.
///
/// The margins of a note view can be held while the person writes in its note, so that a short note's text stays
/// where it is as the note grows or shrinks. Held margins are given up as soon as giving them up moves nothing on
/// screen, when the viewport moves or the person goes on to write somewhere else, and all of them when the viewport's
/// height changes.
#[derive(Clone, Debug)]
pub struct NotebookView {
    pub(crate) notes: Vec<NoteEntry>,
    margins: NoteViewMargins,
    viewport_height: u32,
    room_below_last_note: u32,
    pub(crate) run: LaidOutRun,
    pub(crate) run_place: Option<RunPlace>,
    pub(crate) places_left_behind: HashMap<BlockId, PlaceLeftBehind>,
    held_margins: Vec<HeldMargins>,
    pub(crate) placed_without_paper: Placed,
    pub(crate) placed: Placed,
    paper_above_first_note: u64,
    viewport_offset: u64,
    scrolled_distance: i64,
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
            room_below_last_note: 0,
            run: LaidOutRun::default(),
            run_place: None,
            places_left_behind: HashMap::new(),
            held_margins: Vec::new(),
            placed_without_paper: Placed::default(),
            placed: Placed::default(),
            paper_above_first_note: 0,
            viewport_offset: 0,
            scrolled_distance: 0,
            anchor: None,
        };
        view.place_again(Anchoring::KeepWhatIsOnScreen);
        view
    }

    /// Replaces the laid out blocks. The viewport anchor keeps its block where it was on screen, if that block is
    /// still laid out.
    ///
    /// A note whose every block is in the run has its exact note height from then on, even after its blocks leave
    /// the run. When the run starts inside a note, blocks laid out or let go of above a block that stays leave that
    /// block where it was in its note. When the run comes to the start of that note and the block can no longer stay,
    /// because the blocks above it turned out taller or shorter than the estimate left room for, the note's estimated
    /// height changes by as much as the block moves, so the notebook height changes by that much too.
    pub fn set_laid_out_run(&mut self, run: LaidOutRun) {
        self.remember_places_left_behind(&run);
        self.run_place = self.run_place_kept(&run);
        self.run = run;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Holds the margins of `note`'s note view at their size now, while the note grows or shrinks, until giving
    /// them up would move nothing on screen. Margins already held stay as they were held, and a note put back
    /// that holds no block yet is not held, since it has no margins on screen to keep.
    ///
    /// Every move of the viewport gives up the held margins it can, and so does
    /// [`Self::give_up_still_margins`].
    pub fn hold_note_view_margins(&mut self, note: NoteId) {
        let holds_no_block = self
            .notes
            .iter()
            .any(|entry| entry.id == note && entry.block_count == 0);
        if holds_no_block || self.held_margins.iter().any(|held| held.note == note) {
            return;
        }
        if let Some(held) = self.placing().margins_now(note) {
            self.held_margins.push(held);
        }
    }

    /// Gives up every held margin whose giving up moves nothing on screen, as when the person goes on to write
    /// somewhere else.
    pub fn give_up_still_margins(&mut self) {
        let mut index = 0;
        while index < self.held_margins.len() {
            let mut given_up = self.clone();
            given_up.held_margins.remove(index);
            given_up.place_again(Anchoring::KeepWhatIsOnScreen);
            if given_up.shows_what(self) {
                *self = given_up;
            } else {
                index += 1;
            }
        }
    }

    /// Tells the view an edit changed a note: it now holds `block_count` blocks, and its blocks grew by
    /// `height_change` pixels, or shrank when it is negative. Its exact note height, or its estimate when none is
    /// known, changes by as much, so the parts of the note that are not laid out keep their heights. The viewport
    /// anchor keeps its block where it was on screen.
    pub fn change_note(&mut self, note: NoteId, block_count: u64, height_change: i64) {
        let Some(entry) = self.notes.iter_mut().find(|entry| entry.id == note) else {
            return;
        };
        let changed = |height: u32| {
            let height = i64::from(height).saturating_add(height_change).max(0);
            u32::try_from(height).unwrap_or(u32::MAX)
        };
        entry.block_count = block_count;
        self.places_left_behind
            .retain(|_, place| place.note != note);
        match entry.exact_height.as_mut() {
            Some(exact) => *exact = changed(*exact),
            None => entry.estimated_height = changed(entry.estimated_height),
        }
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Tells the view an edit removed a note, with every block of it, so its note view goes. The viewport anchor
    /// keeps its block where it was on screen. Any margins held for the note are given up.
    pub fn remove_note(&mut self, note: NoteId) {
        self.notes.retain(|entry| entry.id != note);
        self.held_margins.retain(|held| held.note != note);
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Tells the view an edit put a note back, at `index` among the notes, holding no block until
    /// [`Self::change_note`] says what it holds. The viewport anchor keeps its block where it was on screen.
    pub fn insert_note(&mut self, index: usize, note: NoteId) {
        let entry = NoteEntry {
            id: note,
            block_count: 0,
            exact_height: None,
            estimated_height: 0,
        };
        self.notes.insert(index.min(self.notes.len()), entry);
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Changes the height of the viewport, keeping the viewport anchor, and gives up every held margin.
    pub fn set_viewport_height(&mut self, viewport_height: u32) {
        self.viewport_height = viewport_height;
        self.held_margins.clear();
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Keeps `room` pixels at the end of the notebook view, below the last note, for a control there. The room is
    /// the end of the last note view's bottom margin when that margin is at least as tall as the room; otherwise
    /// the notebook view goes on below the last note view by as much as the room needs. The viewport anchor keeps
    /// its block where it was on screen.
    pub fn set_room_below_last_note(&mut self, room: u32) {
        self.room_below_last_note = room;
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// The room kept at the end of the notebook view, below the last note, in whole pixels.
    #[must_use]
    pub const fn room_below_last_note(&self) -> u32 {
        self.room_below_last_note
    }

    /// Moves the viewport so that the anchor's block sits where the anchor says, as far as the notebook view's ends
    /// allow. Any blank paper above the first note goes.
    pub fn set_viewport_anchor(&mut self, anchor: ViewportAnchor) {
        self.anchor = Some(anchor);
        self.place_again(Anchoring::Explicit);
        self.give_up_still_margins();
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

    /// Moves the viewport to the start of the notebook view. Any blank paper above the first note goes.
    pub fn scroll_to_start(&mut self) {
        let before = self.viewport_position();
        self.scrolled_distance -= before;
        self.set_viewport_position(0);
        self.give_up_still_margins();
    }

    /// Moves the viewport to the end of the notebook view.
    pub fn scroll_to_end(&mut self) {
        self.move_viewport_to(u64::MAX);
    }

    /// How far scrolling has moved the viewport through the notebook since the view opened, towards the end when
    /// positive: the sum of every move by [`Self::scroll_by`], [`Self::scroll_to`], [`Self::scroll_to_start`] and
    /// [`Self::scroll_to_end`].
    ///
    /// Keeping the viewport anchor and putting blank paper right change the viewport offset without moving what is
    /// on screen, and are not counted, so between two frames everything drawn in both moves by the change in this.
    #[must_use]
    pub const fn scrolled_distance(&self) -> i64 {
        self.scrolled_distance
    }

    /// The blank paper above the first note, left where blocks above the viewport turned out shorter than their
    /// estimate. The viewport offset is 0 whenever there is any.
    #[must_use]
    pub const fn paper_above_first_note(&self) -> u64 {
        self.paper_above_first_note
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

    /// The height of the whole notebook view: every note view and note separator, any blank paper above the first
    /// note, and any room the notebook view goes on by below the last note view.
    #[must_use]
    pub const fn notebook_height(&self) -> u64 {
        self.placed.notebook_height
    }

    /// The notes, in notebook order, with every exact note height known so far.
    #[must_use]
    pub fn notes(&self) -> &[NoteEntry] {
        &self.notes
    }

    /// How far the top of `note`'s note view is from the top of the notebook view, or `None` when the view holds no
    /// such note.
    #[must_use]
    pub fn note_view_top(&self, note: NoteId) -> Option<u64> {
        let index = self.notes.iter().position(|entry| entry.id == note)?;
        let separator_height = u64::from(self.margins.separator_height);
        Some(
            index
                .checked_sub(1)
                .map_or(self.paper_above_first_note, |before| {
                    self.placed.separator_tops[before] + separator_height
                }),
        )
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

    /// The laid out block `block`, with its block top, or `None` when it is not laid out.
    #[must_use]
    pub fn placed(&self, block: BlockId) -> Option<&PlacedBlock> {
        self.placed
            .blocks
            .iter()
            .find(|placed| placed.block == block)
    }

    /// The viewport anchor on the laid out block `block`, as far below the viewport top as the block is now, or
    /// `None` when it is not laid out.
    #[must_use]
    pub fn viewport_anchor_on(&self, block: BlockId) -> Option<ViewportAnchor> {
        let placed = self.placed(block)?;
        Some(ViewportAnchor {
            block,
            distance_below_viewport_top: signed_difference(placed.block_top, self.viewport_offset),
        })
    }

    /// The laid out blocks that the viewport shows some of, in notebook order.
    #[must_use]
    pub fn blocks_in_viewport(&self) -> Vec<PlacedBlock> {
        let viewport_bottom = self.viewport_bottom();
        self.placed
            .blocks
            .iter()
            .filter(|placed| {
                placed.bottom() > self.viewport_offset && placed.block_top < viewport_bottom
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

    fn viewport_position(&self) -> i64 {
        signed_difference(self.viewport_offset, self.paper_above_first_note)
    }

    fn placing(&self) -> Placing<'_> {
        Placing {
            notes: &self.notes,
            run: &self.run,
            run_place: self.run_place,
            held: &self.held_margins,
            margins: self.margins,
            viewport_height: self.viewport_height,
            room_below_last_note: self.room_below_last_note,
        }
    }

    fn shows_what(&self, other: &Self) -> bool {
        let blocks_still = |shown: &Self, compared: &Self| {
            shown.blocks_in_viewport().iter().all(|placed| {
                compared.placed.block(placed.block).is_some_and(|there| {
                    shown.screen_y(placed.block_top) == compared.screen_y(there.block_top)
                })
            })
        };
        let separator_height = u64::from(self.margins.separator_height);
        let separators_still = self
            .placed
            .separator_tops
            .iter()
            .zip(&other.placed.separator_tops)
            .all(|(here, there)| {
                let shown = |view: &Self, top: u64| {
                    top + separator_height > view.viewport_offset && top < view.viewport_bottom()
                };
                !(shown(self, *here) || shown(other, *there))
                    || self.screen_y(*here) == other.screen_y(*there)
            });
        blocks_still(self, other) && blocks_still(other, self) && separators_still
    }

    fn screen_y(&self, notebook_y: u64) -> i64 {
        signed_difference(notebook_y, self.viewport_offset)
    }

    pub(crate) fn place_again(&mut self, anchoring: Anchoring) {
        self.placed_without_paper = self.placing().place();
        for (index, height) in &self.placed_without_paper.exact_heights {
            self.notes[*index].exact_height = Some(*height);
        }
        let position = self.viewport_position();
        let anchored = self.anchor.and_then(|anchor| {
            let placed = self.placed_without_paper.block(anchor.block)?;
            let distance = anchor.distance_below_viewport_top;
            let on_screen = distance < i64::from(self.viewport_height)
                && distance + i64::from(placed.height) > 0;
            let anchored = signed_difference(placed.block_top, 0) - distance;
            match anchoring {
                Anchoring::KeepWhatIsOnScreen if on_screen => Some(anchored),
                Anchoring::KeepWhatIsOnScreen | Anchoring::KeepViewportOffset => None,
                Anchoring::Explicit => Some(anchored.max(0)),
            }
        });
        let lowest = anchored.unwrap_or(position);
        let largest = signed_difference(
            self.placed_without_paper
                .notebook_height
                .saturating_sub(u64::from(self.viewport_height)),
            0,
        );
        self.set_viewport_position(lowest.min(largest));
    }

    fn move_viewport_to(&mut self, viewport_offset: u64) {
        let before = self.viewport_position();
        let offset = viewport_offset.min(self.largest_viewport_offset());
        let position = signed_difference(offset, self.paper_above_first_note);
        self.scrolled_distance += position - before;
        self.set_viewport_position(position);
        self.give_up_still_margins();
    }

    fn set_viewport_position(&mut self, position: i64) {
        let paper = position.min(0).unsigned_abs();
        self.viewport_offset = position.max(0).unsigned_abs();
        self.paper_above_first_note = paper;
        self.placed = self.placed_without_paper.below_paper(paper);
        self.anchor = self.anchor_at_viewport_top();
    }

    fn anchor_at_viewport_top(&self) -> Option<ViewportAnchor> {
        let blocks = &self.placed.blocks;
        let at_top = blocks
            .iter()
            .find(|placed| placed.bottom() > self.viewport_offset)
            .or_else(|| blocks.last())?;
        Some(ViewportAnchor {
            block: at_top.block,
            distance_below_viewport_top: signed_difference(at_top.block_top, self.viewport_offset),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchoring {
    KeepWhatIsOnScreen,
    KeepViewportOffset,
    Explicit,
}

pub fn signed_difference(minuend: u64, subtrahend: u64) -> i64 {
    if minuend >= subtrahend {
        i64::try_from(minuend - subtrahend).unwrap_or(i64::MAX)
    } else {
        i64::try_from(subtrahend - minuend).map_or(i64::MIN, |difference| -difference)
    }
}
