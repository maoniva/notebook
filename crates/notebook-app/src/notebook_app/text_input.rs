use geometry::{Point, Rect};
use host_contract::{
    Composition, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, WritingDirection,
};

use super::NotebookApp;

impl TextInputDocument for NotebookApp {
    fn text_len(&self) -> InputOffset {
        self.shell().text_len()
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.shell().text_in_range(range)
    }

    fn selection(&self) -> InputSelection {
        TextInputDocument::selection(&*self.shell())
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.shell().composing_range()
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.shell().line_rects(range)
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.shell().character_rects(range)
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        self.shell().caret_rect(offset)
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        self.shell().offset_at_point(point)
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        self.shell().unit_boundary(offset, unit, direction)
    }

    fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.shell().writing_direction(offset)
    }

    fn has_step_to_undo(&self) -> bool {
        self.shell().has_step_to_undo()
    }

    fn has_step_to_redo(&self) -> bool {
        self.shell().has_step_to_redo()
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.shell.borrow_mut().replace_range(range, text);
    }

    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) {
        self.shell
            .borrow_mut()
            .replace_range_as_own_step(range, text);
    }

    fn set_composing(&mut self, composition: Composition) {
        self.shell.borrow_mut().set_composing(composition);
    }

    fn end_composing(&mut self) {
        self.shell.borrow_mut().end_composing();
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.shell.borrow_mut().set_selection(selection);
    }
}
