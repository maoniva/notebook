use geometry::{Point, Rect};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates,
    DescribesControls, Role,
};

use super::NotebookApp;

const NOTEBOOK_VIEW_CONTROL: &str = "notebook view";

impl DescribesControls for NotebookApp {
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        if let (Some(_), Some(state)) = (&self.view, self.host_state) {
            descriptions.push(ControlDescription {
                id: ControlId::new(NOTEBOOK_VIEW_CONTROL, 0),
                parent: None,
                role: Role::TextArea,
                label: "Notebook".to_owned(),
                value: None,
                rect: Rect::new(Point::new(0.0, 0.0), state.area.size),
                states: ControlStates::NONE.with_if(
                    ControlState::Focused,
                    self.model.window_focused() && self.model.notebook_view_focused(),
                ),
                place_in_set: None,
                problem: None,
            });
        }
        self.describe_new_note_control(&mut descriptions);
        self.describe_sidebars(&mut descriptions);
        if let Some(toolbar) = self
            .toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.placed)
        {
            toolbar.describe(&mut descriptions);
        }
        self.describe_notebook_dialog(&mut descriptions);
        self.mark_focused(descriptions)
    }
}

impl NotebookApp {
    fn mark_focused(&self, descriptions: ControlDescriptions) -> ControlDescriptions {
        let focused = self.keyboard_focus.focused();
        if focused == self.keyboard_focus.main() {
            return descriptions;
        }
        let mut marked = ControlDescriptions::default();
        for description in descriptions.as_slice() {
            let mut description = description.clone();
            if description.id == focused {
                description.states = description.states.with(ControlState::Focused);
            }
            marked.push(description);
        }
        marked
    }
}
