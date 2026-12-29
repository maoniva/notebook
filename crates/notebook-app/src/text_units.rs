use std::ops::Range;

use geometry::Point;
use notebook_editor::{SelectingBy, TextUnitsAt};
use notebook_model::{Selection, SelectionEnd, TextOffset, TextPosition};

use crate::caret_placing::PlacingCaret;

impl TextUnitsAt for PlacingCaret<'_> {
    fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<SelectionEnd>> {
        if let Some(first_block) = self.note_date_at(point) {
            let note_date = Selection::of_note_date(first_block);
            return Some(note_date.anchor..note_date.head);
        }
        let position = self.text_position_at(point)?;
        let text = match by {
            SelectingBy::Character => Some(position..position),
            SelectingBy::Word => Some(self.word_at(point).unwrap_or(position..position)),
            SelectingBy::Block => {
                Some(TextPosition::start_of(position.block)..self.end_of(position.block)?)
            }
        }?;
        Some(SelectionEnd::Text(text.start)..SelectionEnd::Text(text.end))
    }

    fn word_drawn_at(&self, point: Point) -> Option<Range<SelectionEnd>> {
        if self.note_date_at(point).is_some() {
            return self.text_unit_at(point, SelectingBy::Word);
        }
        let word = self.word_at(point)?;
        let text = self.loaded(word.start.block)?.block.text();
        let blank = text[word.start.text_offset.get()..word.end.text_offset.get()]
            .trim()
            .is_empty();
        let word = SelectionEnd::Text(word.start)..SelectionEnd::Text(word.end);
        (!blank && self.text_is_drawn_at(point, &word)).then_some(word)
    }

    fn text_is_drawn_at(&self, point: Point, text: &Range<SelectionEnd>) -> bool {
        let Some(block) = self
            .block_at(self.notebook_y(point))
            .map(|placed| placed.block)
        else {
            return false;
        };
        let (start, end) = (text.start.text_position(), text.end.text_position());
        let from = if start.block == block {
            start.text_offset.get()
        } else {
            0
        };
        let to = if end.block == block {
            end.text_offset.get()
        } else {
            self.loaded(block)
                .map_or(0, |loaded| loaded.block.text().len())
        };
        from < to
            && self
                .text_rects(block, &(from..to))
                .iter()
                .any(|rect| rect.contains(point))
    }

    fn comes_before(&self, one: SelectionEnd, other: SelectionEnd) -> bool {
        one.comes_before(other, |block| self.library.place_of(block))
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
            Some(TextPosition::new(
                placed.block,
                TextOffset::new(text, offset).ok()?,
            ))
        };
        Some(at(word.start)?..at(word.end)?)
    }
}
