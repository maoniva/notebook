use std::cell::RefMut;
use std::rc::Rc;

use geometry::{Point, Rect};
use host_contract::{
    Composition, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, WritingDirection,
};

use crate::describing::{moved_from_place, moved_to_place};
use crate::view_tree::leaf::Leaf;

/// The text input document of an overlay's or the focused leaf, or of a leaf that holds its own text input, as the kit
/// lends it to the host: its rectangles moved from the leaf's own coordinates into the app area, a point the host
/// gives moved back, and whether the host wrote to it.
pub struct LeafDocument<A> {
    pub(crate) leaf: Rc<dyn Leaf<A>>,
    pub(crate) place: Point,
    pub(crate) written: bool,
}

impl<A: 'static> LeafDocument<A> {
    fn document(&self) -> RefMut<'_, dyn TextInputDocument> {
        self.leaf
            .text_input()
            .expect("a leaf lent as the text input document holds one")
    }

    fn moved(&self, rect: Rect) -> Rect {
        moved_to_place(rect, self.place)
    }

    fn moved_rects(&self, rects: Vec<RangeRect>) -> Vec<RangeRect> {
        rects
            .into_iter()
            .map(|range_rect| RangeRect {
                rect: self.moved(range_rect.rect),
                ..range_rect
            })
            .collect()
    }
}

impl<A: 'static> TextInputDocument for LeafDocument<A> {
    fn text_len(&self) -> InputOffset {
        self.document().text_len()
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.document().text_in_range(range)
    }

    fn selection(&self) -> InputSelection {
        self.document().selection()
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.document().composing_range()
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let rects = self.document().line_rects(range);
        self.moved_rects(rects)
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let rects = self.document().character_rects(range);
        self.moved_rects(rects)
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        let rect = self.document().caret_rect(offset);
        self.moved(rect)
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        self.document()
            .offset_at_point(moved_from_place(point, self.place))
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        self.document().unit_boundary(offset, unit, direction)
    }

    fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.document().writing_direction(offset)
    }

    fn has_step_to_undo(&self) -> bool {
        self.document().has_step_to_undo()
    }

    fn has_step_to_redo(&self) -> bool {
        self.document().has_step_to_redo()
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.document().replace_range(range, text);
        self.written = true;
    }

    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) {
        self.document().replace_range_as_own_step(range, text);
        self.written = true;
    }

    fn set_composing(&mut self, composition: Composition) {
        self.document().set_composing(composition);
        self.written = true;
    }

    fn end_composing(&mut self) {
        self.document().end_composing();
        self.written = true;
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.document().set_selection(selection);
        self.written = true;
    }
}
