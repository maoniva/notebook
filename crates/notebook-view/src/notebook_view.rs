use std::collections::HashMap;

use geometry::{WHOLE_SHARE, whole_pixels_difference};
use notebook_model::{BlockId, NoteId};

use crate::far_places::PlaceLeftBehind;
use crate::note_view_margins::{NoteSpacing, NoteViewMargins};
use crate::placing::{HeldMargins, NoteContent, Placed, Placing, RunPlace};
use crate::view_places::Anchoring;
pub use crate::view_places::{PlacedBlock, ViewportAnchor};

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

/// How many pixels at each end of the viewport the platform covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoveredEnds {
    /// At the viewport's top, as a status bar does.
    pub top: u32,
    /// At its foot, as a home indicator does.
    pub bottom: u32,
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
/// A short note's margins follow its size: when an edit changes them, its note view's top keeps its place on screen
/// in place of the viewport anchor's block, if that block is in the note, so the note's text moves by as much as its
/// top margin changes. While margins are held, as while an on-screen keyboard is up, each note an edit changes keeps the
/// margins it had before its first change. Held margins can be given up a share at a time, and the room below the last
/// note taken away a part at a time, so that the text eases into place once the keyboard is gone.
#[derive(Clone, Debug)]
pub struct NotebookView {
    pub(crate) notes: Vec<NoteEntry>,
    margins: NoteViewMargins,
    pub(crate) note_date_height: u32,
    pub(crate) viewport_height: u32,
    pub(crate) room_below_last_note: u32,
    pub(crate) run: LaidOutRun,
    pub(crate) run_place: Option<RunPlace>,
    pub(crate) places_left_behind: HashMap<BlockId, PlaceLeftBehind>,
    pub(crate) room_past_end: u32,
    pub(crate) margins_held: bool,
    pub(crate) share_of_held_margins_kept: u32,
    pub(crate) notes_changed_since_run: Vec<NoteId>,
    pub(crate) held_margins: Vec<HeldMargins>,
    pub(crate) placed_without_paper: Placed,
    pub(crate) placed: Placed,
    paper_above_first_note: u64,
    viewport_offset: u64,
    scrolled_distance: i64,
    pub(crate) anchor: Option<ViewportAnchor>,
}

impl NotebookView {
    /// A notebook view of `notes`, in notebook order, with no block laid out, under a viewport `viewport_height`
    /// pixels tall.
    #[must_use]
    pub fn new(notes: Vec<NoteEntry>, margins: NoteViewMargins, viewport_height: u32) -> Self {
        let mut view = Self {
            notes,
            margins,
            note_date_height: 0,
            viewport_height,
            room_below_last_note: 0,
            run: LaidOutRun::default(),
            run_place: None,
            places_left_behind: HashMap::new(),
            room_past_end: 0,
            margins_held: false,
            share_of_held_margins_kept: WHOLE_SHARE,
            notes_changed_since_run: Vec::new(),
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

    /// Tells the view an edit changed a note: it now holds `block_count` blocks, and its blocks grew by
    /// `height_change` pixels, or shrank when it is negative. Its exact note height, or its estimate when none is
    /// known, changes by as much, so the parts of the note that are not laid out keep their heights. What is on
    /// screen keeps its place, as the notebook view's description says.
    pub fn change_note(&mut self, note: NoteId, block_count: u64, height_change: i64) {
        self.hold_margins_of(note);
        if !self.notes_changed_since_run.contains(&note) {
            self.notes_changed_since_run.push(note);
        }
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
            estimated_height: self.note_date_height,
        };
        self.notes.insert(index.min(self.notes.len()), entry);
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Changes the height of the viewport, keeping the viewport anchor, and gives up every held margin, which the
    /// notes hold again on their next change while margins are held.
    pub fn set_viewport_height(&mut self, viewport_height: u32) {
        self.viewport_height = viewport_height;
        self.held_margins.clear();
        self.place_again(Anchoring::KeepWhatIsOnScreen);
    }

    /// Changes how much of its margins every note view keeps, keeping the viewport anchor as far as the notebook
    /// view's ends allow, and gives up every held margin. No note height changes.
    pub fn set_note_spacing(&mut self, spacing: NoteSpacing) {
        self.margins.spacing = spacing;
        self.held_margins.clear();
        self.place_again(Anchoring::MoveToAnchor);
    }

    /// Moves the viewport so that the anchor's block sits where the anchor says, as far as the notebook view's ends
    /// allow. Any blank paper above the first note goes.
    pub fn set_viewport_anchor(&mut self, anchor: ViewportAnchor) {
        self.anchor = Some(anchor);
        self.place_again(Anchoring::MoveToAnchor);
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
    /// note, and any room the notebook view goes on by below the last note view and past its end.
    #[must_use]
    pub const fn notebook_height(&self) -> u64 {
        self.placed.notebook_height
    }

    /// The top of a place `height` pixels tall at the end of the last note view, or right below that note's blocks
    /// when its bottom margin is shorter than the place, or `None` when there is no note. A place that tall fits in
    /// the notebook view once [`Self::set_room_below_last_note`] keeps as much room.
    #[must_use]
    pub fn top_of_place_below_last_note(&self, height: u32) -> Option<u64> {
        let last = self.placed.note_contents.last()?;
        let at_the_end = self
            .placed
            .last_note_view_bottom
            .saturating_sub(u64::from(height));
        Some(at_the_end.max(last.bottom()))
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

    /// The viewport offset that goes to `note`, so that as much of it as fits shows between the `covered` ends of the
    /// viewport. `None` when the view holds no such note.
    ///
    /// That is its note view's top. A note whose last block would then end below the room between them is scrolled on
    /// until it ends there, but no further than one line of body text below the covered top to its note date, or to its
    /// first block when no note date shows. Where its top margin is shorter than the covered top and that line, the
    /// viewport stops before the note view's top, with the line above the note whatever its height.
    #[must_use]
    pub fn viewport_offset_at_note(&self, note: NoteId, covered: CoveredEnds) -> Option<u64> {
        let content = self.placed.note_content(note)?;
        let offset_with_a_line_above_note_start = content
            .note_date_top()
            .saturating_sub(u64::from(covered.top) + self.margins.spacing.line_height_in_pixels());
        let offset_with_note_end_clear = (content.bottom() + u64::from(covered.bottom))
            .saturating_sub(u64::from(self.viewport_height));
        let offset_with_top_margin = self
            .note_view_top(note)?
            .min(offset_with_a_line_above_note_start);
        Some(
            offset_with_note_end_clear
                .clamp(offset_with_top_margin, offset_with_a_line_above_note_start),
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
            distance_below_viewport_top: whole_pixels_difference(
                placed.block_top,
                self.viewport_offset,
            ),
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

    pub(crate) fn largest_viewport_offset(&self) -> u64 {
        self.placed
            .notebook_height
            .saturating_sub(u64::from(self.viewport_height))
    }

    pub(crate) fn viewport_position(&self) -> i64 {
        whole_pixels_difference(self.viewport_offset, self.paper_above_first_note)
    }

    pub(crate) fn placing(&self) -> Placing<'_> {
        Placing {
            notes: &self.notes,
            run: &self.run,
            run_place: self.run_place,
            held: &self.held_margins,
            share_of_held_kept: self.share_of_held_margins_kept,
            margins: self.margins,
            note_date_height: self.note_date_height,
            viewport_height: self.viewport_height,
            room_below_last_note: self.room_below_last_note,
            room_past_end: self.room_past_end,
        }
    }

    /// How far the notebook y `notebook_y` is below the viewport top, in whole pixels: negative above it.
    #[must_use]
    pub fn distance_below_viewport_top(&self, notebook_y: u64) -> i64 {
        whole_pixels_difference(notebook_y, self.viewport_offset)
    }

    pub(crate) fn place_again(&mut self, anchoring: Anchoring) {
        let anchor_note_before = self
            .anchor
            .and_then(|anchor| self.placed.note_content_of(anchor.block))
            .filter(|before| {
                anchoring == Anchoring::KeepEditedNoteView
                    || self.notes_changed_since_run.contains(&before.note)
            });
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
            let anchored = anchor_note_before
                .and_then(|before| {
                    self.viewport_position_keeping_note_view_whose_top_margin_changed(before)
                })
                .unwrap_or_else(|| whole_pixels_difference(placed.block_top, 0) - distance);
            match anchoring {
                Anchoring::KeepWhatIsOnScreen | Anchoring::KeepEditedNoteView if on_screen => {
                    Some(anchored)
                }
                Anchoring::KeepWhatIsOnScreen
                | Anchoring::KeepEditedNoteView
                | Anchoring::KeepViewportOffset => None,
                Anchoring::MoveToAnchor => Some(anchored.max(0)),
            }
        });
        let lowest = anchored.unwrap_or(position);
        let largest = whole_pixels_difference(
            self.placed_without_paper
                .notebook_height
                .saturating_sub(u64::from(self.viewport_height)),
            0,
        );
        self.set_viewport_position(lowest.min(largest));
    }

    fn viewport_position_keeping_note_view_whose_top_margin_changed(
        &self,
        before: NoteContent,
    ) -> Option<i64> {
        let now = self.placed_without_paper.note_content(before.note)?;
        if now.top_margin == before.top_margin {
            return None;
        }
        let distance = self.distance_below_viewport_top(before.note_view_top());
        Some(whole_pixels_difference(now.note_view_top(), 0) - distance)
    }

    fn move_viewport_to(&mut self, viewport_offset: u64) {
        let before = self.viewport_position();
        let offset = viewport_offset.min(self.largest_viewport_offset());
        let position = whole_pixels_difference(offset, self.paper_above_first_note);
        self.scrolled_distance += position - before;
        self.set_viewport_position(position);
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
            distance_below_viewport_top: whole_pixels_difference(
                at_top.block_top,
                self.viewport_offset,
            ),
        })
    }
}
