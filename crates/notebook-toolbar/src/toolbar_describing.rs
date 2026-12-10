use geometry::Rect;
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

use crate::bar_controls::Press;
use crate::controls::MORE;
use crate::toolbar::Toolbar;

impl Toolbar {
    /// Adds the toolbar to `descriptions`: a group labelled "Toolbar" holding each control of its row, scrolled into
    /// the bar or not, from the leading end, then the open menu, labelled as the more control is, holding its item.
    /// A control keeps its id while the toolbar lives, whichever controls the row holds beside it.
    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let toolbar = ControlId::new(TOOLBAR_CONTROL, 0);
        descriptions.push(group_description(
            toolbar,
            Role::Group,
            "Toolbar",
            self.row.rect(),
        ));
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
        let Some(menu) = self.open_menu() else {
            return;
        };
        let menu_id = ControlId::new(MORE_MENU_CONTROL, 0);
        descriptions.push(group_description(
            menu_id,
            Role::Menu,
            MORE.label,
            menu.rect(),
        ));
        if let Some(item) =
            menu.control_description(0, ControlId::new(MORE_MENU_CONTROL, 1), Some(menu_id))
        {
            descriptions.push(item);
        }
    }
}

/// Whether `id` is one the toolbar describes: itself, one of its controls, its open menu or the menu's item.
#[must_use]
pub fn is_toolbar_control(id: ControlId) -> bool {
    id.control == TOOLBAR_CONTROL || id.control == MORE_MENU_CONTROL
}

const TOOLBAR_CONTROL: &str = "toolbar";

const MORE_MENU_CONTROL: &str = "more menu";

const fn part_key(control: usize) -> u64 {
    control as u64 + 1
}

fn group_description(id: ControlId, role: Role, label: &str, rect: Rect) -> ControlDescription {
    ControlDescription {
        id,
        parent: None,
        role,
        label: label.to_owned(),
        value: None,
        rect,
        states: ControlStates::NONE,
        place_in_set: None,
        problem: None,
    }
}
