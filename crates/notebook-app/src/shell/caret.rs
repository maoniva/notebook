use geometry::Rect;
use host_contract::{EventOutcome, HostRequest, HostTime};
use notebook_drawing::{NotesShift, ViewportSelection, caret_rect_in_viewport};
use notebook_editor::{Action, WindowFocus};
use notebook_model::Selection;

use super::NotebookShell;
use crate::caret_placing::PlacingCaret;

impl NotebookShell {
    /// The selection, or `None` until the notebook view opens with a block to put the caret in.
    ///
    /// An end at the start of a note date reads as its note's first text position while no note date shows.
    ///
    /// A frame shows a caret as a fill, so this is how a script sees which text position it is at.
    #[must_use]
    pub fn selection(&self) -> Option<Selection> {
        let selection = self.model.selection()?;
        if self.note_dates_show() {
            return Some(selection);
        }
        Some(Selection::of_text(selection.text()))
    }

    /// The caret's rectangle in the last frame, in the app area, or `None` when it drew no caret.
    ///
    /// A frame holds the caret as one fill among many, so this is how a script sees where it was drawn.
    #[must_use]
    pub const fn drawn_caret(&self) -> Option<Rect> {
        self.last_frame.caret
    }

    /// The rectangles the last frame filled behind the note dates and the text the selection covers, in the order it
    /// drew them.
    ///
    /// A host sees the frame's pixels but not which of them are the selection, so this is how a script sees where
    /// it was drawn.
    #[must_use]
    pub fn selection_rects_drawn(&self) -> &[Rect] {
        &self.last_frame.selection_rects
    }

    pub(super) fn placing_caret(&self) -> Option<PlacingCaret<'_>> {
        self.placing_caret_shifted(self.last_frame.shift)
    }

    pub(super) fn placing_caret_shifted(&self, shift: NotesShift) -> Option<PlacingCaret<'_>> {
        Some(PlacingCaret {
            view: self.view.as_ref()?,
            layouts: &self.layouts,
            library: &self.library,
            note_dates: &self.notebook_view_drawing.note_dates,
            picture: self.bounced_picture(self.host_state.as_ref()?),
            shift,
        })
    }

    pub(super) fn app_draws_caret(&self) -> bool {
        self.host_state
            .as_ref()
            .is_some_and(|state| !state.abilities.draws_caret)
    }

    pub(super) fn drawn_selection(&self) -> Option<ViewportSelection> {
        Some(ViewportSelection {
            selection: self.model.text_selection()?,
            filled: !self.host_state.as_ref()?.abilities.draws_selection,
        })
    }

    pub(super) fn caret_in_viewport(&self) -> Option<Rect> {
        let caret = self.selection()?.caret_position()?;
        let view = self.view.as_ref().filter(|_| self.app_draws_caret())?;
        caret_rect_in_viewport(
            view,
            &self.layouts,
            caret,
            self.bounced_picture(self.host_state.as_ref()?),
        )
    }

    pub(super) fn set_window_focus(&mut self, focused: bool, time: HostTime) {
        let focus = if focused {
            WindowFocus::Gained
        } else {
            WindowFocus::Lost
        };
        self.apply_action(Action::FocusWindow(focus), time);
    }

    pub(super) fn wake(&mut self, time: HostTime) -> EventOutcome {
        self.wakes.woken();
        self.save_if_due(time);
        self.retry_closing_if_due(time);
        let lifted = self.wakes.list_drag_hold_is_due(time) && self.lift_held_list_item(time);
        let blink = self.wakes.caret_blink_is_due(time);
        let scrolled = self.wake_notebook_scroller(time);
        let dates = self.relative_dates_are_due(time);
        let note_date = self.wakes.note_date_hold_is_due(time) && self.select_held_note_date(time);
        let spelling = self.wakes.spelling_pause_is_due(time);
        let menu = self.open_spelling_menu_if_due(time);
        let label = self.fade_pressed_switch_label_if_due(time);
        let pane = self.open_settings_pane_if_due(time);
        if lifted || note_date || blink || scrolled || dates || spelling || menu || label || pane {
            self.requests.push(HostRequest::Frame);
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}
