use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

use crate::bar_controls::Press;
use crate::toolbar::Toolbar;

impl Toolbar {
    /// Adds the toolbar to `descriptions`: a group labelled "Toolbar" holding each control of its row, scrolled into
    /// the bar or not, from the leading end.
    /// A control keeps its id while the toolbar lives, whichever controls the row holds beside it.
    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let toolbar = ControlId::new(TOOLBAR_CONTROL, 0);
        descriptions.push(ControlDescription {
            id: toolbar,
            parent: None,
            role: Role::Group,
            label: "Toolbar".to_owned(),
            value: None,
            rect: self.row.rect(),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
        for (place, &control) in self.in_row.iter().enumerate() {
            let id = ControlId::new(TOOLBAR_CONTROL, part_key(control));
            let Some(mut description) = self.row.control_description(place, id, Some(toolbar))
            else {
                continue;
            };
            if self.controls[control].press == Press::More {
                description.states = description
                    .states
                    .with_if(ControlState::Expanded, self.menu_open);
            }
            descriptions.push(description);
        }
    }
}

const TOOLBAR_CONTROL: &str = "toolbar";

const fn part_key(control: usize) -> u64 {
    control as u64 + 1
}
