use geometry::{Point, Rect};
use interface_kit::{ControlDescription, ControlDescriptions, ControlState, ControlStates, Role};

use super::NotebookShell;
use super::keyboard_focus::NOTEBOOK_VIEW;

impl NotebookShell {
    /// The notebook view, as a text area over the app area, focused while the window and the notebook view are; none
    /// before it opens.
    #[must_use]
    pub fn notebook_view_described(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        if let (Some(_), Some(state)) = (&self.view, self.host_state) {
            descriptions.push(ControlDescription {
                id: NOTEBOOK_VIEW,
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
        descriptions
    }
}
