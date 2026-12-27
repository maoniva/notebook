use geometry::{Point, Rect, Size};

use super::NotebookShell;

const REACH_SIDEWAYS: f32 = 28.0;
const START_REACH_ABOVE_ITS_LINE: f32 = 13.0;
const END_REACH_BELOW_ITS_LINE: f32 = 31.0;

impl NotebookShell {
    pub(super) fn platform_selection_handle_lies_at(&self, point: Point) -> bool {
        if !self.platform_runs_selection_gestures() {
            return false;
        }
        let Some(selection) = self
            .selection()
            .filter(|selection| !selection.text().is_caret())
        else {
            return false;
        };
        let (start, end) = self.text_ends_in_order(selection);
        let start_reach = self
            .caret_rect_on_screen(start)
            .map(|line| reach_around(line, START_REACH_ABOVE_ITS_LINE, 0.0));
        let end_reach = self
            .caret_rect_on_screen(end)
            .map(|line| reach_around(line, 0.0, END_REACH_BELOW_ITS_LINE));
        [start_reach, end_reach]
            .into_iter()
            .flatten()
            .any(|reach| reach.contains(point))
    }
}

fn reach_around(line: Rect, above: f32, below: f32) -> Rect {
    Rect::new(
        Point::new(line.origin.x - REACH_SIDEWAYS, line.origin.y - above),
        Size::new(
            2.0_f32.mul_add(REACH_SIDEWAYS, line.size.width),
            line.size.height + above + below,
        ),
    )
}
