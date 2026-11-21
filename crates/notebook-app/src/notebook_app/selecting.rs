use geometry::{Point, pixels_from_whole_u32};
use host_contract::{EventOutcome, HostRequest, HostTime, Modifiers, ScrollReason};
use notebook_editor::{DragScrolling, PointerSelecting, SelectingBy, UnmovedChange};

use notebook_view::NotebookView;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn start_selecting(
        &mut self,
        point: Point,
        modifiers: Modifiers,
        time: HostTime,
    ) -> EventOutcome {
        let Some(state) = self.host_state else {
            return EventOutcome::Ignored;
        };
        let extended = PointerSelecting::extended(self.model.selection(), modifiers);
        let by = if extended.is_some() {
            self.click_counting.forget();
            SelectingBy::Character
        } else {
            self.click_counting
                .press(point, time, state.preferences.double_click_interval)
        };
        let Some(unit) = self
            .placing_caret()
            .and_then(|placing| placing.text_unit_at(point, by))
        else {
            return EventOutcome::Ignored;
        };
        let (selecting, selection) = PointerSelecting::start(point, unit, by, extended);
        self.apply_unmoved(UnmovedChange::SetSelection(selection));
        self.apply_unmoved(UnmovedChange::LetGoOfTypingFormat);
        self.library.end_undo_step();
        self.pointer_selecting = Some(selecting);
        self.caret_blink.restart(time);
        self.show_toolbar();
        self.report_own_change(false);
        EventOutcome::Handled
    }

    pub(super) fn drag_selection(&mut self, point: Point, time: HostTime) -> bool {
        let Some(selecting) = self.pointer_selecting.as_mut() else {
            return false;
        };
        selecting.follow(point);
        let viewport_offset_before = self.view.as_ref().map(NotebookView::viewport_offset);
        self.scroll_while_selecting(time);
        let viewport_offset = self.view.as_ref().map(NotebookView::viewport_offset);
        let selection_moved = self.follow_pointer_with_selection_head();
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
        let (Some(selecting), Some(view)) = (self.pointer_selecting.as_mut(), self.view.as_mut())
        else {
            return;
        };
        let viewport_offset_before = view.viewport_offset();
        let distance_past = selecting.distance_past_viewport(view.viewport_height());
        selecting.scrolling().follow(view, distance_past, time);
        if view.viewport_offset() != viewport_offset_before {
            self.scroller_move_reason = Some(ScrollReason::Reveal);
        }
    }

    pub(super) fn keep_scrolling_while_selecting(&mut self) {
        let (Some(selecting), Some(view)) = (self.pointer_selecting.as_ref(), self.view.as_ref())
        else {
            return;
        };
        let distance_past = selecting.distance_past_viewport(view.viewport_height());
        if DragScrolling::goes_on(view, distance_past) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_pointer_with_selection_head(&mut self) -> bool {
        let Some(selecting) = self.pointer_selecting.clone() else {
            return false;
        };
        let bottom = pixels_from_whole_u32(self.viewport_height().saturating_sub(1));
        let pointer = selecting.pointer();
        let point = Point::new(pointer.x, pointer.y.clamp(0.0, bottom));
        let Some(selection) = self.placing_caret().and_then(|placing| {
            let unit = placing.text_unit_at(point, selecting.by())?;
            let before_first = placing.comes_before(unit.start, selecting.first_unit_start());
            Some(selecting.selection_to(unit, before_first))
        }) else {
            return false;
        };
        let moved = self.model.selection() != Some(selection);
        if moved {
            self.apply_unmoved(UnmovedChange::SetSelection(selection));
        }
        moved
    }

    pub(super) const fn stop_selecting(&mut self) {
        self.pointer_selecting = None;
    }
}
