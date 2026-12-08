use geometry::{Point, Rect};
use interface_kit::{ControlDescription, ControlDescriptions, ControlStates, Role};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;

impl NotebookShell {
    /// The notebook view, as a text area over the app area; none before it opens.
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
                states: ControlStates::NONE,
                place_in_set: None,
                problem: None,
            });
        }
        descriptions
    }
}
