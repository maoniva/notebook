use std::collections::HashMap;
use std::ops::Range;

use geometry::{Point, Rect, pixels_from_whole_i64, whole_pixels_at_most};
use notebook_drawing::{BlockLayout, NoteDateLayout, ViewportPicture, drawn_note_date_at};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, NoteId, TextOffset, TextPosition};
use notebook_store::NoteBlock;
use notebook_view::{NotebookView, PlacedBlock};

/// How far the notes are drawn from where the viewport offset puts them while a host's scroller moves them: the
/// bounce past an end, in whole pixels, and the scroller's fraction of a pixel past that, as a
/// [`ViewportPicture`] draws them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NotesShift {
    pub bounce: i32,
    pub scroller_fraction: f32,
}

impl NotesShift {
    pub const fn of(picture: ViewportPicture) -> Self {
        Self {
            bounce: picture.bounce,
            scroller_fraction: picture.scroller_fraction,
        }
    }

    /// How far below the top of the app area a place `below_viewport_top` pixels below the viewport's top is drawn.
    pub fn on_screen(self, below_viewport_top: i64) -> f32 {
        pixels_from_whole_i64(below_viewport_top - i64::from(self.bounce)) - self.scroller_fraction
    }
}

pub struct PlacingCaret<'a> {
    pub view: &'a NotebookView,
    pub layouts: &'a HashMap<BlockId, BlockLayout>,
    pub library: &'a OpenLibrary,
    pub note_dates: &'a HashMap<NoteId, NoteDateLayout>,
    pub picture: ViewportPicture,
    pub shift: NotesShift,
}

impl PlacingCaret<'_> {
    pub fn text_position_at(&self, point: Point) -> Option<TextPosition> {
        let notebook_y = self.notebook_y(point);
        if let Some(hit) = self.block_at(notebook_y) {
            return self.position_in_block(hit, point);
        }
        self.position_in_note_margin(notebook_y)
    }

    /// The first block of the note whose note date's words lie at `point`, once that block is loaded.
    pub fn note_date_at(&self, point: Point) -> Option<BlockId> {
        let note = drawn_note_date_at(self.view, self.note_dates, self.picture, point)?;
        let loaded = self.library.loaded_blocks();
        let first = loaded
            .iter()
            .position(|note_block| note_block.note == note)?;
        self.starts_note(first, note)
            .then(|| loaded[first].block.id())
    }

    pub fn notebook_y(&self, point: Point) -> u64 {
        let below_viewport_top =
            i64::from(whole_pixels_at_most(point.y + self.shift.scroller_fraction))
                + i64::from(self.shift.bounce);
        u64::try_from(self.viewport_top() + below_viewport_top).unwrap_or(0)
    }

    fn viewport_top(&self) -> i64 {
        i64::try_from(self.view.viewport_offset()).unwrap_or(i64::MAX)
    }

    pub fn block_at(&self, notebook_y: u64) -> Option<&PlacedBlock> {
        self.view
            .laid_out_blocks()
            .iter()
            .find(|placed| placed.holds(notebook_y))
    }

    pub fn caret_at_launch(&self) -> Option<TextPosition> {
        let viewport_anchor = self.library.notebook()?.viewport_anchor?;
        if let Some(blank_note_start) = self.start_of_blank_last_note_in_viewport() {
            return Some(blank_note_start);
        }
        if viewport_anchor.distance_below_viewport_top.is_none() {
            return self.end_of(viewport_anchor.block);
        }
        let viewport = self.view.viewport_offset()..self.view.viewport_bottom();
        let first_in_viewport = self
            .view
            .laid_out_blocks()
            .iter()
            .find(|placed| viewport.contains(&placed.block_top))
            .map_or(viewport_anchor.block, |placed| placed.block);
        Some(TextPosition::start_of(first_in_viewport))
    }

    fn start_of_blank_last_note_in_viewport(&self) -> Option<TextPosition> {
        let loaded = self.library.loaded_blocks();
        let last_note = loaded.last().filter(|_| self.library.reaches_end())?.note;
        let first = loaded
            .iter()
            .position(|note_block| note_block.note == last_note)?;
        let blank = loaded[first..]
            .iter()
            .all(|note_block| note_block.block.is_blank());
        let viewport = self.view.viewport_offset()..self.view.viewport_bottom();
        let first_block_shown = self.placed(loaded[first].block.id()).is_some_and(|placed| {
            placed.block_top >= viewport.start && placed.bottom() <= viewport.end
        });
        (blank && first_block_shown && self.starts_note(first, last_note))
            .then(|| TextPosition::start_of(loaded[first].block.id()))
    }

    pub fn point_in_block(&self, placed: &PlacedBlock, point: Point) -> Point {
        let block_top_y = self
            .shift
            .on_screen(self.view.distance_below_viewport_top(placed.block_top));
        Point::new(
            point.x - geometry::pixels_from_whole(self.picture.text_left),
            point.y - block_top_y,
        )
    }

    /// Where the characters of `text`, a stretch of the text of `block`, are drawn in the app area: a rectangle for
    /// each line that holds any of them, as tall as the line.
    pub fn text_rects(&self, block: BlockId, text: &Range<usize>) -> Vec<Rect> {
        let (Some(placed), Some(layout)) = (self.placed(block), self.layouts.get(&block)) else {
            return Vec::new();
        };
        let app_area_from_block = self.point_in_block(placed, Point::new(0.0, 0.0));
        layout
            .text_rects(text)
            .into_iter()
            .map(|rect| {
                let origin = Point::new(
                    rect.origin.x - app_area_from_block.x,
                    rect.origin.y - app_area_from_block.y,
                );
                Rect::new(origin, rect.size)
            })
            .collect()
    }

    fn position_in_block(&self, placed: &PlacedBlock, point: Point) -> Option<TextPosition> {
        let note_block = self.loaded(placed.block)?;
        let layout = self.layouts.get(&placed.block)?;
        let in_block = self.point_in_block(placed, point);
        let text = note_block.block.text();
        let (byte, affinity) = layout.text_offset_at(in_block);
        Some(TextPosition {
            affinity,
            ..TextPosition::new(placed.block, TextOffset::new(text, byte).ok()?)
        })
    }

    fn position_in_note_margin(&self, notebook_y: u64) -> Option<TextPosition> {
        let note_index = self
            .view
            .note_separators()
            .iter()
            .filter(|separator_top| **separator_top < notebook_y)
            .count();
        let note = self.view.notes().get(note_index)?.id;
        let loaded = self.library.loaded_blocks();
        let in_note: Vec<usize> = (0..loaded.len())
            .filter(|index| loaded[*index].note == note)
            .collect();
        let (first, last) = (*in_note.first()?, *in_note.last()?);
        let first_top = self.placed(loaded[first].block.id())?.block_top;
        if notebook_y < first_top {
            return self
                .starts_note(first, note)
                .then(|| TextPosition::start_of(loaded[first].block.id()));
        }
        let last_placed = self.placed(loaded[last].block.id())?;
        let last_bottom = last_placed.bottom();
        if notebook_y >= last_bottom && self.ends_note(last, note) {
            return self.end_of(loaded[last].block.id());
        }
        None
    }

    fn starts_note(&self, index: usize, note: NoteId) -> bool {
        let loaded = self.library.loaded_blocks();
        index.checked_sub(1).map_or_else(
            || self.library.reaches_start(),
            |before| loaded[before].note != note,
        )
    }

    fn ends_note(&self, index: usize, note: NoteId) -> bool {
        self.library
            .loaded_blocks()
            .get(index + 1)
            .map_or_else(|| self.library.reaches_end(), |after| after.note != note)
    }

    pub fn end_of(&self, block: BlockId) -> Option<TextPosition> {
        Some(TextPosition::end_of(&self.loaded(block)?.block))
    }

    pub fn loaded(&self, block: BlockId) -> Option<&NoteBlock> {
        self.library.loaded_note_block(block)
    }

    fn placed(&self, block: BlockId) -> Option<&PlacedBlock> {
        self.view.placed(block)
    }
}
