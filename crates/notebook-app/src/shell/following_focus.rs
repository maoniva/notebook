use geometry::Point;
use host_contract::{
    Key, KeyEvent, ModifierKey, NamedKey, PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{ControlId, FocusCause, FocusRequest, ViewsSeen};
use notebook_editor::{Action, NamedAction};
use notebook_notes_sidebar::SEARCH_FIELD;

use super::NotebookShell;

/// The notebook view's id, the control the kit's keyboard focus starts on and returns to.
pub const NOTEBOOK_VIEW: ControlId = ControlId::new("notebook view", 0);

impl NotebookShell {
    pub(super) fn focus_is_on(&self, control: ControlId) -> bool {
        self.kit_focus == Some(control)
    }

    pub(super) fn leaves_key_to_kit(key: &KeyEvent) -> bool {
        key.key == Key::Named(NamedKey::Tab) && key.modifiers.contains(ModifierKey::Control)
    }

    pub(super) fn key_names_action_here(&self, action: NamedAction) -> bool {
        self.model.notebook_view_focused() || self.applies_off_the_notebook_view(action)
    }

    pub(super) fn applies_off_the_notebook_view(&self, action: NamedAction) -> bool {
        if self.search_field_has_focus() || self.dialog_or_settings_pane_shows() {
            action.applies_wherever_the_focus_is()
        } else {
            action.applies_while_another_control_has_the_focus()
        }
    }

    pub(super) fn focus_follows_pointer(&mut self, pointer: &PointerEvent) {
        if pointer.phase == PointerPhase::Down && pointer.button == Some(PointerButton::Primary) {
            self.focus_follows_press_at(pointer.position);
        }
    }

    pub(super) fn focus_follows_press_at(&mut self, point: Point) {
        if self.kind_of_hit(point).lets_text_gestures_begin() {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
    }

    pub(super) fn focus_notebook_view(&mut self) {
        self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
    }

    pub(super) fn ask_for_focus(&mut self, control: ControlId, cause: FocusCause) {
        self.focus_request_with_raise
            .ask(control, cause, self.kit_focus);
    }

    pub(crate) fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.focus_request_with_raise.take()
    }

    pub(crate) fn follow_kit_focus(&mut self, views: &ViewsSeen) {
        let keyboard_rises = self
            .focus_request_with_raise
            .keyboard_rises_as_views_settle(views);
        self.follow_kit_focus_onto_or_off_notebook_view(views);
        self.follow_place_of_day_picker(views.text_input_under_overlay);
        self.follow_text_input_under_sidebar_dialog(views.text_input_under_overlay);
        if keyboard_rises {
            self.raise_keyboard();
        }
    }

    fn follow_kit_focus_onto_or_off_notebook_view(&mut self, views: &ViewsSeen) {
        let focused = views.focus.focused;
        if self.kit_focus == Some(focused) || !views.described.describes(focused) {
            return;
        }
        let was_on_notebook_view = self.kit_focus.map_or_else(
            || self.model.notebook_view_focused(),
            |before| before == NOTEBOOK_VIEW,
        );
        self.kit_focus = Some(focused);
        let on_notebook_view = focused == NOTEBOOK_VIEW;
        if on_notebook_view == was_on_notebook_view {
            return;
        }
        self.apply_action(
            Action::FocusNotebookView(on_notebook_view),
            self.last_event_time,
        );
        if on_notebook_view {
            self.start_text_input();
        } else if focused == SEARCH_FIELD {
            self.end_composition_and_hand_text_input_to_a_kit_field();
        } else {
            self.end_composition_and_stop_text_input();
        }
    }
}
