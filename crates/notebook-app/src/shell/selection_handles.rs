use geometry::Point;
use interface_kit::selection_handle_lies_at;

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
        selection_handle_lies_at(
            point,
            self.caret_rect_on_screen(start),
            self.caret_rect_on_screen(end),
        )
    }
}
