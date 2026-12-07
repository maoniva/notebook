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

    /// The new note control, while it is drawn.
    #[must_use]
    pub fn new_note_control_described(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.describe_new_note_control(&mut descriptions);
        descriptions
    }

    /// The strip's two groups, or the desktop sidebars' panels and buttons.
    #[must_use]
    pub fn sidebars_described(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.describe_sidebars(&mut descriptions);
        descriptions
    }

    /// The info sidebar's note headers, their lines and their Note Actions buttons.
    #[must_use]
    pub fn info_sidebar_described(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.describe_info_sidebar(&mut descriptions);
        descriptions
    }
}
