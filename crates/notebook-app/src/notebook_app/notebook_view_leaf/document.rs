use std::cell::RefCell;
use std::rc::Rc;

use geometry::{Point, Rect, Vector};
use host_contract::{
    Composition, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, WritingDirection,
};

use crate::shell::NotebookShell;

pub(super) struct NotebookViewDocument {
    shell: Rc<RefCell<NotebookShell>>,
}

impl NotebookViewDocument {
    pub(super) const fn of(shell: Rc<RefCell<NotebookShell>>) -> Self {
        Self { shell }
    }

    fn place(&self) -> Vector {
        self.shell.borrow().notebook_view_place()
    }

    fn in_own_coordinates(&self, rect: Rect) -> Rect {
        rect.moved_by(self.place().reversed())
    }

    fn rects_in_own_coordinates(&self, rects: Vec<RangeRect>) -> Vec<RangeRect> {
        rects
            .into_iter()
            .map(|range_rect| RangeRect {
                rect: self.in_own_coordinates(range_rect.rect),
                ..range_rect
            })
            .collect()
    }
}

impl TextInputDocument for NotebookViewDocument {
    fn text_len(&self) -> InputOffset {
        self.shell.borrow().text_len()
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.shell.borrow().text_in_range(range)
    }

    fn selection(&self) -> InputSelection {
        TextInputDocument::selection(&*self.shell.borrow())
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.shell.borrow().composing_range()
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let rects = self.shell.borrow().line_rects(range);
        self.rects_in_own_coordinates(rects)
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let rects = self.shell.borrow().character_rects(range);
        self.rects_in_own_coordinates(rects)
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        let rect = self.shell.borrow().caret_rect(offset);
        self.in_own_coordinates(rect)
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        let in_area = point.moved_by(self.place());
        self.shell.borrow().offset_at_point(in_area)
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        self.shell.borrow().unit_boundary(offset, unit, direction)
    }

    fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.shell.borrow().writing_direction(offset)
    }

    fn has_step_to_undo(&self) -> bool {
        self.shell.borrow().has_step_to_undo()
    }

    fn has_step_to_redo(&self) -> bool {
        self.shell.borrow().has_step_to_redo()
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
