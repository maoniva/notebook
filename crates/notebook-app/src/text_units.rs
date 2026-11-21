use std::ops::Range;

use geometry::Point;
use notebook_editor::{SelectingBy, TextUnitsAt};
use notebook_model::{TextOffset, TextPosition};

use crate::caret_placing::PlacingCaret;

impl TextUnitsAt for PlacingCaret<'_> {
    fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<TextPosition>> {
        let position = self.text_position_at(point)?;
        match by {
            SelectingBy::Character => Some(position..position),
            SelectingBy::Word => Some(self.word_at(point).unwrap_or(position..position)),
            SelectingBy::Block => {
                Some(TextPosition::start_of(position.block)..self.end_of(position.block)?)
            }
        }
    }

    fn comes_before(&self, one: TextPosition, other: TextPosition) -> bool {
        let place = |position: TextPosition| self.library.place_of(position.block);
        (place(one), one.text_offset.get()) < (place(other), other.text_offset.get())
    }
}

impl PlacingCaret<'_> {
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
