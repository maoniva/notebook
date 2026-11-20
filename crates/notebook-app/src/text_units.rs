use std::ops::Range;

use geometry::Point;
use notebook_editor::SelectingBy;
use notebook_model::{TextOffset, TextPosition};

use crate::caret_placing::{PlacingCaret, start_of};

impl PlacingCaret<'_> {
    /// The stretch of text a press or a drag at `point` selects, by character, word or block: the text position
    /// nearest the point, the word under it, or the block it is in.
    pub fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<TextPosition>> {
        let position = self.text_position_at(point)?;
        match by {
            SelectingBy::Character => Some(position..position),
            SelectingBy::Word => Some(self.word_at(point).unwrap_or(position..position)),
            SelectingBy::Block => Some(start_of(position.block)..self.end_of(position.block)?),
        }
    }

    /// Whether `one` comes before `other` in the notebook, by the order of the loaded blocks.
    pub fn comes_before(&self, one: TextPosition, other: TextPosition) -> bool {
        let place = |position: TextPosition| {
            self.library
                .loaded_blocks()
                .iter()
                .position(|note_block| note_block.block.id() == position.block)
        };
        (place(one), one.text_offset.get()) < (place(other), other.text_offset.get())
    }

    fn word_at(&self, point: Point) -> Option<Range<TextPosition>> {
        let placed = self.block_at(self.notebook_y(point))?;
        let text = self.loaded(placed.block)?.block.text();
        let word = self
            .layouts
            .get(&placed.block)?
            .word_at(self.point_in_block(placed, point));
        let at = |offset| {
            Some(TextPosition {
                block: placed.block,
                text_offset: TextOffset::new(text, offset).ok()?,
            })
        };
        Some(at(word.start)?..at(word.end)?)
    }
}
