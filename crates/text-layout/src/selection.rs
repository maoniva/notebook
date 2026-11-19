use std::ops::Range;

use geometry::{Point, Rect, Size};

use crate::paragraph::ParagraphLayout;

impl ParagraphLayout {
    /// The rectangles that show `selected`, a range of UTF-8 byte offsets into the paragraph's text, from the
    /// paragraph's top left corner: one for each line the range touches, as tall as the line.
    ///
    /// A line the selection runs on from is filled to `right_edge`, and so is the last line when `runs_on` says the
    /// selection goes on past the paragraph's end, so that a selection across lines and blocks reads as one stretch.
    /// An empty range that does not run on gives no rectangle.
    #[must_use]
    pub fn selection_rects(
        &self,
        selected: Range<usize>,
        runs_on: bool,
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
            let fills_to_edge = if is_last {
                runs_on
            } else {
                selected.end > line_end
            };
            if start == end && !fills_to_edge {
                continue;
            }
            let left = self.x_on_line(index, start);
            let right = if fills_to_edge {
                right_edge.max(left)
            } else {
                self.x_on_line(index, end)
            };
            rects.push(Rect::new(
                Point::new(left, whole_f32(line.top)),
                Size::new(right - left, whole_f32(line.height)),
            ));
        }
        rects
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

fn whole_f32(pixels: u32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX))
}
