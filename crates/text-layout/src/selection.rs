use std::ops::Range;

use geometry::{Point, Rect, Size, pixels_from_whole_u32};

use crate::paragraph::ParagraphLayout;

impl ParagraphLayout {
    /// The rectangles that show `selected`, a range of UTF-8 byte offsets into the paragraph's text, from the
    /// paragraph's top left corner: one for each line the range touches, as tall as the line.
    ///
    /// A line the selection runs on from within the paragraph is filled to `right_edge`, so that a selection across
    /// the lines of a paragraph reads as one stretch. `line_break_when_run_on` is the width of the paragraph's line
    /// break when the selection goes on past the paragraph's end, and `None` when it stops in it: the last line is then
    /// filled that far past the end of its text and no further, so the blank space after a paragraph stays unfilled
    /// and an empty paragraph shows a mark that wide. An empty range that does not run on gives no rectangle.
    #[must_use]
    pub fn selection_rects(
        &self,
        selected: Range<usize>,
        line_break_when_run_on: Option<f32>,
        right_edge: f32,
    ) -> Vec<Rect> {
        let lines = self.lines();
        let mut rects = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let is_last = index + 1 == lines.len();
            let line_end = if is_last {
                line.text_range.end
            } else {
                lines[index + 1].text_range.start
            };
            let start = selected.start.max(line.text_range.start);
            let end = selected.end.min(line_end);
            if start > end || selected.end < line.text_range.start {
                continue;
            }
            let runs_on_from_line = if is_last {
                line_break_when_run_on.is_some()
            } else {
                selected.end > line_end
            };
            if start == end && !runs_on_from_line {
                continue;
            }
            let left = self.x_on_line(index, start);
            let right = match (runs_on_from_line, is_last) {
                (false, _) => self.x_on_line(index, end),
                (true, false) => right_edge.max(left),
                (true, true) => self.x_on_line(index, end) + line_break_when_run_on.unwrap_or(0.0),
            };
            rects.push(Rect::new(
                Point::new(left, pixels_from_whole_u32(line.top)),
                Size::new(right - left, pixels_from_whole_u32(line.height)),
            ));
        }
        rects
    }

    /// The rectangles of the characters of `text`, a range of UTF-8 byte offsets into the paragraph's text, from the
    /// paragraph's top left corner: one for each line that holds any of them, as tall as the line and as wide as they
    /// are.
    #[must_use]
    pub fn text_rects(&self, text: &Range<usize>) -> Vec<Rect> {
        self.lines()
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let start = text.start.max(line.text_range.start);
                let end = text.end.min(line.text_range.end);
                (start < end).then(|| {
                    let left = self.x_on_line(index, start);
                    let width = self.x_on_line(index, end) - left;
                    Rect::new(
                        Point::new(left, pixels_from_whole_u32(line.top)),
                        Size::new(width, pixels_from_whole_u32(line.height)),
                    )
                })
            })
            .collect()
    }

    fn x_on_line(&self, line_index: usize, text_offset: usize) -> f32 {
        let stops = &self.caret_stops[line_index];
        stops
            .iter()
            .rev()
            .find(|stop| stop.text_offset <= text_offset)
            .or_else(|| stops.first())
            .map_or(0.0, |stop| stop.x)
    }
}
