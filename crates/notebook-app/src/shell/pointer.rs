use geometry::Point;
use host_contract::{
    EventOutcome, HitKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, PointerShape,
};

use notebook_editor::{Action, ToolbarShowing};
use notebook_model::Selection;

use super::NotebookShell;

/// A finger that touched down on the paper beside a note, and whether the toolbar showed as it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FingerInMargin {
    pointer: PointerId,
    toolbar_shown_at_down: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MouseButtonsHeld {
    any_button: bool,
    button_of_drag_a_remote_change_ended: bool,
}

impl MouseButtonsHeld {
    pub(super) const fn any_button(self) -> bool {
        self.any_button
    }

    const fn button_of_drag_a_remote_change_ended(self) -> bool {
        self.button_of_drag_a_remote_change_ended
    }

    pub(super) fn follow_pointer(&mut self, pointer: &PointerEvent) {
        if pointer.kind != PointerKind::Mouse {
            return;
        }
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Down => self.any_button = true,
            PointerPhase::Up | PointerPhase::Cancel => self.any_button = false,
            PointerPhase::Enter | PointerPhase::Move | PointerPhase::Leave => return,
        }
        if primary || pointer.phase == PointerPhase::Cancel {
            self.button_of_drag_a_remote_change_ended = false;
        }
    }

    pub(super) const fn follow_drag_ended_by_remote_change(&mut self) {
        self.button_of_drag_a_remote_change_ended = true;
    }

    pub(super) const fn follow_changed_selection(&mut self) {
        self.button_of_drag_a_remote_change_ended = false;
    }
}

impl NotebookShell {
    pub(super) fn handle_notebook_view_pointer(
        &mut self,
        pointer: PointerEvent,
        time: HostTime,
    ) -> EventOutcome {
        let toolbar_shown_at_down = self.model.toolbar() == ToolbarShowing::Shown;
        self.hide_toolbar_for_finger_press(&pointer);
        if pointer.phase == PointerPhase::Down && self.model.toolbar() == ToolbarShowing::Shown {
            self.close_more_menu();
        }
        if self.finger_going_down_on_selection_handle_is_the_platforms(&pointer) {
            return EventOutcome::Ignored;
        }
        if let Some(outcome) = self.list_drag_takes_pointer(&pointer, time) {
            return outcome;
        }
        if let Some(outcome) = self.note_date_takes_pointer(&pointer, time) {
            return outcome;
        }
        if let Some(outcome) = self.finger_tap_takes_pointer(&pointer, toolbar_shown_at_down, time)
        {
            return outcome;
        }
        if pointer.kind != PointerKind::Mouse {
            return EventOutcome::Ignored;
        }
        let primary = pointer.button == Some(PointerButton::Primary);
        let secondary = pointer.button == Some(PointerButton::Secondary);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if !self.drag_selection(pointer.position, time) {
                    self.follow_mouse_hover(pointer.position, time);
                }
                EventOutcome::Handled
            }
            PointerPhase::Down if primary => {
                self.end_composition_for_own_change();
                if self.platform_runs_selection_gestures() {
                    EventOutcome::Ignored
                } else {
                    self.start_selecting(pointer.position, pointer.modifiers, time)
                }
            }
            PointerPhase::Up if primary => {
                self.stop_selecting(time);
                EventOutcome::Handled
            }
            PointerPhase::Down if secondary => {
                let misspelled = self.underlined_word_at(pointer.position);
                self.focus_follows_press_at(pointer.position);
                if misspelled.is_some_and(|word| self.select_misspelled_word(word, time)) {
                    EventOutcome::Handled
                } else if self.platform_runs_selection_gestures() {
                    EventOutcome::Ignored
                } else {
                    self.show_toolbar_on_right_click(pointer.position, time)
                }
            }
            PointerPhase::Cancel => {
                self.cancel_selecting();
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn follow_mouse_hover(&mut self, point: Point, time: HostTime) {
        self.show_pointer_shape(point);
        if !self
            .mouse_buttons_held
            .button_of_drag_a_remote_change_ended()
            && !self.sidebar_edge_holds(point)
        {
            self.show_toolbar_for_mouse_move(time);
        }
    }

    pub(super) fn follow_pointer_over_the_sidebars(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) {
        self.hide_toolbar_for_finger_pressed_on_a_sidebar(pointer);
        self.follow_mouse_hover_where_no_leaf_lies(pointer, time);
    }

    fn hide_toolbar_for_finger_pressed_on_a_sidebar(&mut self, pointer: &PointerEvent) {
        let point = pointer.position;
        if is_finger_press(pointer) && self.a_sidebar_holds(point) && !self.toolbar_contains(point)
        {
            self.hide_toolbar();
        }
    }

    pub(super) fn end_selection_for_mouse_cancel_with_no_button_held(
        &mut self,
        pointer: &PointerEvent,
        button_held_before: bool,
    ) {
        if pointer.kind == PointerKind::Mouse
            && pointer.phase == PointerPhase::Cancel
            && !button_held_before
        {
            self.cancel_selecting();
        }
    }

    pub(super) fn end_selection_for_mouse_primary_release(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) {
        if pointer.kind == PointerKind::Mouse
            && pointer.phase == PointerPhase::Up
            && pointer.button == Some(PointerButton::Primary)
        {
            self.stop_selecting(time);
        }
    }

    fn follow_mouse_hover_where_no_leaf_lies(&mut self, pointer: &PointerEvent, time: HostTime) {
        if is_mouse_enter_or_move(pointer)
            && !self.mouse_buttons_held.any_button()
            && (self.strip_side_panes_hold(pointer.position)
                || self.toolbar_contains(pointer.position)
                || self.new_note_control_contains(pointer.position))
        {
            self.follow_mouse_hover(pointer.position, time);
        }
    }

    fn hide_toolbar_for_finger_press(&mut self, pointer: &PointerEvent) {
        if is_finger_press(pointer) && !self.platform_takes_finger_on_text(pointer.position) {
            self.hide_toolbar();
        }
    }

    fn finger_going_down_on_selection_handle_is_the_platforms(
        &self,
        pointer: &PointerEvent,
    ) -> bool {
        is_finger_press(pointer)
            && !self.list_drag.dragging.is_pressed()
            && self.platform_selection_handle_lies_at(pointer.position)
    }

    fn finger_tap_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        toolbar_shown_at_down: bool,
        time: HostTime,
    ) -> Option<EventOutcome> {
        self.tap_on_misspelled_word_takes_pointer(pointer, time)
            .or_else(|| self.tap_in_margin_takes_pointer(pointer, toolbar_shown_at_down, time))
    }

    fn tap_in_margin_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        toolbar_shown_at_down: bool,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind != PointerKind::Finger || !self.platform_runs_selection_gestures() {
            return None;
        }
        let finger_in_margin = self
            .finger_in_margin
            .filter(|finger| finger.pointer == pointer.pointer);
        match pointer.phase {
            PointerPhase::Down => {
                self.finger_in_margin = (self.kind_of_hit(pointer.position) == HitKind::Background)
                    .then_some(FingerInMargin {
                        pointer: pointer.pointer,
                        toolbar_shown_at_down,
                    });
                self.finger_in_margin.map(|_| EventOutcome::Handled)
            }
            PointerPhase::Up => {
                let finger = finger_in_margin?;
                self.finger_in_margin = None;
                self.place_caret_after_tap_in_margin(
                    pointer.position,
                    finger.toolbar_shown_at_down,
                    time,
                );
                Some(EventOutcome::Handled)
            }
            PointerPhase::Cancel if finger_in_margin.is_some() => {
                self.finger_in_margin = None;
                Some(EventOutcome::Handled)
            }
            _ => None,
        }
    }

    fn place_caret_after_tap_in_margin(
        &mut self,
        point: Point,
        toolbar_shown_at_down: bool,
        time: HostTime,
    ) {
        let near = self
            .placing_caret()
            .and_then(|placing| placing.text_position_at(point));
        let Some(caret) =
            near.or_else(|| self.model.text_selection().map(|selection| selection.head))
        else {
            return;
        };
        let caret_tapped_in_place =
            self.keyboard_is_up() && self.selection() == Some(Selection::caret(caret));
        self.end_composition_for_own_change();
        self.apply_action(
            Action::Press {
                selection: Selection::caret(caret),
                button: PointerButton::Primary,
            },
            time,
        );
        if near.is_none() {
            return;
        }
        if caret_tapped_in_place && !toolbar_shown_at_down {
            self.apply_action(Action::ShowToolbar, time);
        }
        self.raise_keyboard();
    }

    pub(super) fn keyboard_is_up(&self) -> bool {
        self.host_state
            .as_ref()
            .is_some_and(|state| state.area.keyboard.is_some())
    }

    pub(super) fn kind_of_hit(&self, point: Point) -> HitKind {
        if self.toolbar_contains(point) {
            return HitKind::Toolbar;
        }
        if self.sidebar_controls_lie_at(point) {
            return HitKind::Control;
        }
        self.kind_of_hit_on_notebook_view(point)
    }

    fn sidebar_controls_lie_at(&self, point: Point) -> bool {
        self.a_sidebar_holds(point) || self.sidebar_button_holds(point)
    }

    fn a_sidebar_holds(&self, point: Point) -> bool {
        self.strip_side_panes_hold(point) || self.desktop_sidebar_holds(point)
    }

    pub(crate) fn kind_of_hit_on_notebook_view(&self, point: Point) -> HitKind {
        if self.platform_selection_handle_lies_at(point) {
            return HitKind::SelectionHandle;
        }
        if self.new_note_control_contains(point)
            || self.list_marker_at(point, self.primary_pointer()).is_some()
        {
            return HitKind::Control;
        }
        let over_a_block = self.placing_caret().is_some_and(|placing| {
            let notebook_y = placing.notebook_y(point);
            self.last_frame
                .blocks
                .iter()
                .any(|placed| placed.holds(notebook_y))
        });
        if over_a_block && self.misspelled_word_to_tap_at(point).is_some() {
            HitKind::TextTakingTaps
        } else if over_a_block {
            HitKind::Text
        } else {
            HitKind::Background
        }
    }

    pub(crate) fn notebook_view_is_bare_at(&self, point: Point) -> bool {
        match self.kind_of_hit_on_notebook_view(point) {
            HitKind::Background => !self.a_note_date_lies_at(point),
            HitKind::Text | HitKind::TextTakingTaps => !self.text_column_spans(point.x),
            HitKind::SelectionHandle
            | HitKind::Control
            | HitKind::ControlLettingPans
            | HitKind::Toolbar
            | HitKind::KeepsPans => false,
        }
    }

    fn text_column_spans(&self, x: f32) -> bool {
        self.host_state.as_ref().is_some_and(|state| {
            let picture = self.picture(state);
            let left = geometry::pixels_from_whole(picture.text_left);
            (left..left + f32::from(picture.text_width)).contains(&x)
        })
    }

    pub(super) fn primary_pointer(&self) -> PointerKind {
        self.host_state
            .as_ref()
            .map_or(PointerKind::Mouse, |state| state.abilities.primary_pointer)
    }

    pub(super) fn platform_runs_selection_gestures(&self) -> bool {
        self.host_state
            .as_ref()
            .is_some_and(|state| state.abilities.handles_selection_gestures)
    }

    fn platform_takes_finger_on_text(&self, point: Point) -> bool {
        self.platform_runs_selection_gestures()
            && self.kind_of_hit(point).lets_text_gestures_begin()
    }

    pub(super) fn show_pointer_shape(&mut self, point: Point) {
        if self.sidebar_edge_holds(point) {
            self.ask_for_pointer_shape(PointerShape::ResizeSideways);
            return;
        }
        let shape = match self.kind_of_hit(point) {
            HitKind::Text | HitKind::TextTakingTaps | HitKind::SelectionHandle => {
                PointerShape::Text
            }
            HitKind::Control
            | HitKind::ControlLettingPans
            | HitKind::Toolbar
            | HitKind::KeepsPans
            | HitKind::Background => PointerShape::Arrow,
        };
        self.ask_for_pointer_shape(shape);
    }

    pub(super) fn ask_for_pointer_shape(&mut self, shape: PointerShape) {
        if self.pointer_shape.replace(shape) != Some(shape) {
            self.requests.push(HostRequest::PointerShape(shape));
        }
    }
}

pub(super) fn is_finger_press(pointer: &PointerEvent) -> bool {
    pointer.kind == PointerKind::Finger && pointer.phase == PointerPhase::Down
}

fn is_mouse_enter_or_move(pointer: &PointerEvent) -> bool {
    pointer.kind == PointerKind::Mouse
        && matches!(pointer.phase, PointerPhase::Enter | PointerPhase::Move)
}
