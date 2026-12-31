use geometry::{Point, Rect, Size};
use host_contract::{
    Composition, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, WritingDirection,
};

use super::editing::{FieldUnit, boundary};
use super::{TextField, one_line};

impl TextField {
    fn clamped(&self, offset: InputOffset) -> usize {
        let mut offset = offset.0.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }

    pub(super) fn line_rect(&self, start: InputOffset, end: InputOffset) -> Rect {
        let left = self.x_at(start);
        let line_height = f32::from(self.theme.sizes.text_field.line_height);
        Rect::new(
            Point::new(left, self.text_origin().y),
            Size::new((self.x_at(end) - left).max(0.0), line_height),
        )
    }

    fn line_rect_inside_the_text_room(&self, range: InputRange) -> Rect {
        let line = self.line_rect(range.start, range.end);
        let room = self.text_room();
        let inside = |x: f32| x.clamp(room.origin.x, room.origin.x + room.size.width);
        let left = inside(line.origin.x);
        let right = inside(line.origin.x + line.size.width);
        Rect::new(
            Point::new(left, line.origin.y),
            Size::new(right - left, line.size.height),
        )
    }

    pub(super) fn selection_ends_inside_the_text_room(&self) -> [Rect; 2] {
        let selected = self.line_rect_inside_the_text_room(self.selection.range());
        let width = f32::from(self.theme.sizes.text_field_caret_width);
        let end_at = |x: f32| {
            Rect::new(
                Point::new(x - width / 2.0, selected.origin.y),
                Size::new(width, selected.size.height),
            )
        };
        [
            end_at(selected.origin.x),
            end_at(selected.origin.x + selected.size.width),
        ]
    }
}

impl TextInputDocument for TextField {
    fn text_len(&self) -> InputOffset {
        InputOffset(self.text.len())
    }

    fn text_in_range(&self, range: InputRange) -> String {
        let start = self.clamped(range.start);
        let end = self.clamped(range.end).max(start);
        self.text[start..end].to_owned()
    }

    fn selection(&self) -> InputSelection {
        self.selection
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.composing
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        vec![RangeRect {
            range,
            rect: self.line_rect_inside_the_text_room(range),
        }]
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        let mut rects = Vec::new();
        let mut at = self.clamped(range.start);
        let end = self.clamped(range.end);
        while at < end {
            let Some(next) = boundary(&self.text, at, FieldUnit::Character, TextDirection::Forward)
            else {
                break;
            };
            rects.push(RangeRect {
                range: InputRange {
                    start: InputOffset(at),
                    end: InputOffset(next),
                },
                rect: self.line_rect(InputOffset(at), InputOffset(next)),
            });
            at = next;
        }
        rects
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        let width = f32::from(self.theme.sizes.text_field_caret_width);
        let mut rect = self.line_rect(offset, offset);
        rect.size.width = width;
        rect.origin.x -= width / 2.0;
        rect
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        self.offset_at_x(point.x)
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        let unit = match unit {
            TextUnit::Character => FieldUnit::Character,
            TextUnit::Word => FieldUnit::Word,
            TextUnit::Sentence | TextUnit::Line | TextUnit::Paragraph | TextUnit::Document => {
                FieldUnit::Line
            }
        };
        boundary(&self.text, self.clamped(offset), unit, direction).map(InputOffset)
    }

    fn writing_direction(&self, _offset: InputOffset) -> WritingDirection {
        WritingDirection::LeftToRight
    }

    fn has_step_to_undo(&self) -> bool {
        false
    }

    fn has_step_to_redo(&self) -> bool {
        false
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        let range = InputRange {
            start: InputOffset(self.clamped(range.start)),
            end: InputOffset(self.clamped(range.end)),
        };
        self.replace(range, &one_line(text));
    }

    fn set_composing(&mut self, composition: Composition) {
        if composition.text.is_empty() && self.composing.is_none() {
            return;
        }
        let start = self.clamped(composition.range.start);
        let end = self.clamped(composition.range.end).max(start);
        let text = one_line(&composition.text);
        self.text.replace_range(start..end, &text);
        self.composing = (!text.is_empty()).then_some(InputRange {
            start: InputOffset(start),
            end: InputOffset(start + text.len()),
        });
        let inside = |offset: InputOffset| InputOffset(start + offset.0.min(text.len()));
        self.selection = InputSelection {
            anchor: inside(composition.selection_in_text.start),
            head: inside(composition.selection_in_text.end),
        };
    }

    fn end_composing(&mut self) {
        self.composing = None;
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.selection = InputSelection {
            anchor: InputOffset(self.clamped(selection.anchor)),
            head: InputOffset(self.clamped(selection.head)),
        };
    }
}
