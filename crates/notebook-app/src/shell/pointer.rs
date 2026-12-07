use geometry::Point;
use host_contract::{
    EventOutcome, HitKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, PointerShape,
};

use notebook_editor::{Action, ToolbarShowing};
use notebook_model::Selection;

use super::{NotebookShell, Screen};

/// A finger that touched down on the paper beside a note, and whether the toolbar showed as it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FingerInMargin {
    pointer: PointerId,
    toolbar_shown_at_down: bool,
}

impl NotebookShell {
    pub(super) fn handle_pointer_beside_the_strip(
        &mut self,
        pointer: PointerEvent,
        time: HostTime,
    ) -> EventOutcome {
        if let Some(outcome) = self.chrome_or_toolbar_takes_pointer(&pointer, time) {
            return outcome;
        }
        self.handle_pointer_beside_the_screens(pointer, time)
    }

    pub(super) fn handle_pointer_beside_the_screens(
        &mut self,
        pointer: PointerEvent,
        time: HostTime,
    ) -> EventOutcome {
        let toolbar_shown_at_down = self.model.toolbar() == ToolbarShowing::Shown;
        if pointer.kind == PointerKind::Finger
            && pointer.phase == PointerPhase::Down
            && !self.platform_takes_finger_on_text(pointer.position)
        {
            self.hide_toolbar();
        }
        if let Some(outcome) = self.new_note_control_takes_pointer(&pointer, time) {
            return outcome;
        }
        if let Some(outcome) = self.list_drag_takes_pointer(&pointer, time) {
            return outcome;
        }
        if let Some(outcome) =
            self.tap_in_margin_takes_pointer(&pointer, toolbar_shown_at_down, time)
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
                    self.show_pointer_shape(pointer.position);
                    self.show_toolbar_for_mouse_move(time);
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
                if self.platform_runs_selection_gestures() {
                    EventOutcome::Ignored
                } else {
                    self.show_toolbar_on_right_click(pointer.position, time)
                }
            }
            PointerPhase::Up if secondary => EventOutcome::Handled,
            PointerPhase::Cancel => {
                self.cancel_selecting();
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn chrome_or_toolbar_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        self.follow_pointer_with_chrome(pointer, time);
        self.toolbar_takes_pointer(pointer, time)
            .or_else(|| self.sidebars_take_pointer(pointer, time))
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
                None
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
        let Some(caret) = near.or_else(|| self.model.selection().map(|selection| selection.head))
        else {
            return;
        };
        let caret_tapped_in_place =
            self.keyboard_is_up() && self.model.selection() == Some(Selection::caret(caret));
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

    fn keyboard_is_up(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.area.keyboard.is_some())
    }

    pub(super) fn kind_of_hit(&self, point: Point) -> HitKind {
        [
            Screen::Dialogs,
            Screen::Menus,
            Screen::Toolbar,
            Screen::Sidebars,
            Screen::NotebookView,
        ]
        .into_iter()
        .map(|screen| self.kind_of_hit_on(screen, point))
        .find(|kind| *kind != HitKind::Background)
        .unwrap_or(HitKind::Background)
    }

    pub(super) fn kind_of_hit_on(&self, screen: Screen, point: Point) -> HitKind {
        let dialog_shows = self.dialog_shows();
        match screen {
            Screen::Dialogs if dialog_shows => {
                if self.dialog_text_contains(point) {
                    HitKind::Text
                } else {
                    HitKind::Toolbar
                }
            }
            Screen::Menus if self.open_menu_contains(point) => HitKind::Toolbar,
            Screen::Toolbar if self.toolbar_contains(point) => HitKind::Toolbar,
            Screen::Sidebars if self.sidebars_hold(point) => HitKind::Control,
            Screen::NotebookView => self.kind_of_hit_on_notebook_view(point),
            _ => HitKind::Background,
        }
    }

    fn kind_of_hit_on_notebook_view(&self, point: Point) -> HitKind {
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
        if over_a_block {
            HitKind::Text
        } else {
            HitKind::Background
        }
    }

    pub(super) fn primary_pointer(&self) -> PointerKind {
        self.host_state
            .map_or(PointerKind::Mouse, |state| state.abilities.primary_pointer)
    }

    pub(super) fn platform_runs_selection_gestures(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.handles_selection_gestures)
    }

    /// Whether a finger at `point` is on the text, where the platform runs its own gestures and says what the touch
    /// did: moved the selection, tapped the caret in place or dragged the scroller, each of which shows or hides the
    /// toolbar itself.
    fn platform_takes_finger_on_text(&self, point: Point) -> bool {
        self.platform_runs_selection_gestures() && self.kind_of_hit(point) == HitKind::Text
    }

    fn show_pointer_shape(&mut self, point: Point) {
        let shape = match self.kind_of_hit(point) {
            HitKind::Text => PointerShape::Text,
            HitKind::Control | HitKind::Toolbar | HitKind::Background => PointerShape::Arrow,
        };
        self.ask_for_pointer_shape(shape);
    }

    pub(super) fn ask_for_pointer_shape(&mut self, shape: PointerShape) {
        if self.pointer_shape.replace(shape) != Some(shape) {
            self.requests.push(HostRequest::PointerShape(shape));
        }
    }
}
