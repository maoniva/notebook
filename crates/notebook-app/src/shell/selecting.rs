use geometry::Point;
use host_contract::{EventOutcome, HostRequest, HostTime, Modifiers, ScrollerMove};
use notebook_editor::SelectingPress;

use notebook_view::NotebookView;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn start_selecting(
        &mut self,
        point: Point,
        modifiers: Modifiers,
        time: HostTime,
    ) -> EventOutcome {
        let Some(state) = &self.host_state else {
            return EventOutcome::Ignored;
        };
        let press = SelectingPress {
            point,
            modifiers,
            time,
            double_click_interval: state.preferences.double_click_interval,
        };
        let on_a_note_date = self.a_note_date_lies_at(point);
        let selection = self.selection();
        let mut selecting = std::mem::take(&mut self.pointer_selecting);
        let action = self
            .placing_caret()
            .and_then(|placing| selecting.press(press, selection, &placing));
        self.pointer_selecting = selecting;
        let Some(action) = action else {
            return if self.pointer_selecting.is_pressed() {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        };
        self.end_composition_for_own_change();
        self.apply_action(action, time);
        if on_a_note_date {
            self.focus_the_notebook_view_by_pointer();
        }
        EventOutcome::Handled
    }

    pub(super) fn show_toolbar_on_right_click(
        &mut self,
        point: Point,
        time: HostTime,
    ) -> EventOutcome {
        self.end_composition_for_own_change();
        let selection = self.selection();
        let mut selecting = std::mem::take(&mut self.pointer_selecting);
        let action = self
            .placing_caret()
            .and_then(|placing| selecting.press_secondary(point, selection, &placing));
        self.pointer_selecting = selecting;
        let Some(action) = action else {
            return EventOutcome::Ignored;
        };
        self.apply_action(action, time);
        EventOutcome::Handled
    }

    pub(super) fn drag_selection(&mut self, point: Point, time: HostTime) -> bool {
        if !self.pointer_selecting.is_pressed() {
            return false;
        }
        self.pointer_selecting.follow(point);
        let viewport_offset_before = self.view.as_ref().map(NotebookView::viewport_offset);
        self.scroll_while_selecting(time);
        let viewport_offset = self.view.as_ref().map(NotebookView::viewport_offset);
        let selection_moved = self.follow_pointer_with_selection_head(time);
        if selection_moved {
            self.report_own_change(false);
        }
        if selection_moved || viewport_offset != viewport_offset_before {
            self.requests.push(HostRequest::Frame);
        }
        self.keep_scrolling_while_selecting();
        true
    }

    pub(super) fn scroll_while_selecting(&mut self, time: HostTime) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let viewport_offset_before = view.viewport_offset();
        self.pointer_selecting.scroll_past_edge(view, time);
        if view.viewport_offset() != viewport_offset_before {
            self.scroller_move = Some(ScrollerMove::Animate);
            self.notebook_view_scrolling.forget_note_gone_to();
        }
    }

    pub(super) fn keep_scrolling_while_selecting(&mut self) {
        if self
            .view
            .as_ref()
            .is_some_and(|view| self.pointer_selecting.scrolls_past_edge(view))
        {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_pointer_with_selection_head(&mut self, time: HostTime) -> bool {
        let selection = self.selection();
        let viewport_height = self.viewport_height();
        let mut selecting = std::mem::take(&mut self.pointer_selecting);
        let action = self.placing_caret().and_then(|placing| {
            selecting.selection_under_pointer(selection, &placing, viewport_height)
        });
        self.pointer_selecting = selecting;
        let Some(action) = action else {
            return false;
        };
        self.end_composition_for_own_change();
        self.apply_action(action, time);
        self.focus_the_notebook_view_by_pointer();
        true
    }

    pub(super) fn stop_selecting(&mut self, time: HostTime) {
        if let Some(released) = self.pointer_selecting.release() {
            self.apply_action(released, time);
        }
    }

    pub(super) const fn cancel_selecting(&mut self) {
        self.pointer_selecting.cancel();
    }
}
