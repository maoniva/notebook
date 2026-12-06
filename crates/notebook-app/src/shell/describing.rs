use geometry::{Point, Rect};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates,
    DescribesControls, Role,
};

use super::{NotebookShell, Screen};

const NOTEBOOK_VIEW_CONTROL: &str = "notebook view";

impl DescribesControls for NotebookShell {
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        for screen in [
            Screen::NotebookView,
            Screen::Sidebars,
            Screen::Toolbar,
            Screen::Dialogs,
        ] {
            self.describe_screen(screen, &mut descriptions);
        }
        descriptions
    }
}

impl NotebookShell {
    /// Adds what `screen` shows to `descriptions`, the control with the keyboard's focus marked focused.
    pub(super) fn describe_screen(&self, screen: Screen, descriptions: &mut ControlDescriptions) {
        let mut own = ControlDescriptions::default();
        match screen {
            Screen::NotebookView => {
                self.describe_notebook_view(&mut own);
                self.describe_new_note_control(&mut own);
            }
            Screen::Sidebars => self.describe_sidebars(&mut own),
            Screen::Toolbar => {
                if let Some(toolbar) = self
                    .toolbar
                    .toolbar
                    .as_ref()
                    .filter(|_| self.toolbar.placed)
                {
                    toolbar.describe(&mut own);
                }
            }
            Screen::Dialogs => self.describe_dialog(&mut own),
            Screen::KeyboardFocus | Screen::Menus | Screen::CoveredTop => {}
        }
        for description in self.mark_focused(own).as_slice() {
            descriptions.push(description.clone());
        }
    }

    fn describe_notebook_view(&self, descriptions: &mut ControlDescriptions) {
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
    }
}

impl NotebookShell {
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
