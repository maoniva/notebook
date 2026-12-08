use host_contract::{HitKind, Key, KeyEvent, ModifierKey, NamedKey, PointerEvent, PointerPhase};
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

    pub(super) const fn key_names_action_here(&self, action: NamedAction) -> bool {
        self.model.notebook_view_focused() || action.applies_wherever_the_focus_is()
    }

    pub(super) fn focus_follows_pointer(&mut self, pointer: &PointerEvent) {
        if pointer.phase == PointerPhase::Down
            && self.kind_of_hit(pointer.position) == HitKind::Text
        {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
    }

    pub(super) fn focus_notebook_view(&mut self) {
        self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
    }

    pub(super) fn ask_for_focus(&mut self, control: ControlId, cause: FocusCause) {
        self.focus_request =
            (!self.focus_is_on(control)).then_some(FocusRequest::MoveTo { control, cause });
    }

    pub(super) fn focus_asked_for_notebook_view(&self) -> bool {
        matches!(
            self.focus_request,
            Some(FocusRequest::MoveTo {
                control: NOTEBOOK_VIEW,
                ..
            })
        )
    }

    pub(super) const fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.focus_request.take()
    }

    pub(super) fn follow_kit_focus(&mut self, views: &ViewsSeen) {
        let focused = views.focus.focused;
        let described = views
            .descriptions
            .as_slice()
            .iter()
            .any(|description| description.id == focused);
        if !described || self.kit_focus == Some(focused) {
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
        let keyboard_raised = std::mem::take(&mut self.keyboard_raise_waits_for_focus);
        if on_notebook_view {
            self.start_text_input();
            if keyboard_raised {
                self.raise_keyboard();
            }
        } else if focused == SEARCH_FIELD {
            self.end_composition_and_hand_text_input_to_a_kit_field();
        } else {
            self.end_composition_and_stop_text_input();
        }
    }
}
