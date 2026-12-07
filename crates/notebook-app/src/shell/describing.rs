use geometry::{Point, Rect};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates,
    DescribesControls, Role,
};

use super::{NotebookShell, Screen};

/// Whether the shell's descriptions take in what the views beside its screens describe, as the order the keyboard's
/// focus moves in does, or leave them to the views, as the host is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Described {
    /// The shell's own controls.
    OwnOnly,
    /// The shell's controls with the views' in their places among them.
    WithViews,
}

const NOTEBOOK_VIEW_CONTROL: &str = "notebook view";

impl DescribesControls for NotebookShell {
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        for screen in [Screen::NotebookViewInput, Screen::Sidebars, Screen::Toolbar] {
            self.describe_screen(screen, Described::WithViews, &mut descriptions);
        }
        descriptions
    }
}

impl NotebookShell {
    pub(super) fn describe_screen(
        &self,
        screen: Screen,
        described: Described,
        descriptions: &mut ControlDescriptions,
    ) {
        let mut own = ControlDescriptions::default();
        match screen {
            Screen::NotebookViewInput => {
                self.describe_notebook_view(&mut own);
                self.describe_new_note_control(&mut own);
            }
            Screen::Sidebars => self.describe_sidebars(described, &mut own),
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
            Screen::StripFade | Screen::KeyboardFocus | Screen::CoveredTop => {}
        }
        let focused = self.keyboard_focus.focused();
        if focused != self.keyboard_focus.main() {
            own.edit(|description| {
                if description.id == focused {
                    description.states = description.states.with(ControlState::Focused);
                }
            });
        }
        descriptions.append(own);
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
