use super::{CLEAR_BUTTON_PART, TextField};
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

impl TextField {
    /// Adds itself inside `parent` as a text field with its text as its value, `problem` as what is wrong with it,
    /// and its clear button inside it while it holds text.
    pub fn describe(
        &self,
        parent: Option<ControlId>,
        problem: Option<&str>,
        descriptions: &mut ControlDescriptions,
    ) {
        self.describe_focused(parent, problem, self.focused, descriptions);
    }

    pub(super) fn describe_focused(
        &self,
        parent: Option<ControlId>,
        problem: Option<&str>,
        focused: bool,
        descriptions: &mut ControlDescriptions,
    ) {
        descriptions.push(ControlDescription {
            id: self.id,
            parent,
            role: Role::TextField,
            label: self.label.clone(),
            value: Some(self.text.clone()),
            rect: self.rect,
            states: ControlStates::NONE.with_if(ControlState::Focused, focused),
            place_in_set: None,
            steps: None,
            problem: problem.map(str::to_owned),
        });
        if let Some(clear) = self.clear_rect() {
            descriptions.push(ControlDescription {
                id: ControlId::new(self.id.control, CLEAR_BUTTON_PART),
                parent: Some(self.id),
                role: Role::Button,
                label: "Clear".to_owned(),
                value: None,
                rect: clear,
                states: ControlStates::NONE,
                place_in_set: None,
                steps: None,
                problem: None,
            });
        }
    }
}
