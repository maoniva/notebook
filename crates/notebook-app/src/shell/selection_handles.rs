use geometry::Point;
use interface_kit::{end_handle_reach, start_handle_reach};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn platform_selection_handle_lies_at(&self, point: Point) -> bool {
        if !self.platform_runs_selection_gestures() || !self.notebook_view_holds_text_input() {
            return false;
        }
        let Some(selection) = self
            .selection()
            .filter(|selection| !selection.text().is_caret())
        else {
            return false;
        };
        let (start, end) = self.text_ends_in_order(selection);
        let start_reach = self.caret_rect_on_screen(start).map(start_handle_reach);
        let end_reach = self.caret_rect_on_screen(end).map(end_handle_reach);
        [start_reach, end_reach]
            .into_iter()
            .flatten()
            .any(|reach| reach.contains(point))
    }
}
