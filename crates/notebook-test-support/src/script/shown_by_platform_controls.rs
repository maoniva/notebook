use geometry::{Rect, Size};
use host_contract::{
    MenuAnchor, MenuPicture, PlatformAlert, PlatformMenu, PlatformMenuButton, PlatformMenuEntry,
    PlatformMenuItem,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

use crate::script::described_steps::{ControlName, DescribedStep};
use crate::script::platform_alert_controls::{place_of_alert_button, with_platform_alert};
use crate::script::pointer_place::PointerStep;
use crate::script::run::described_checks::one_control;

const PLATFORM_MENU: &str = "menu of the platform's";
const FIRST_SUBMENU_LINE: u64 = 1 << 32;
const FIRST_BUTTON_ROW: u64 = 1 << 33;
const BUTTON_ROW: &str = "Button Row";

/// What a step does on an open menu, alert or day picker of the platform's, which the platform takes in place of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepOnShownByPlatform {
    /// It chooses the menu's item at this place, as [`PlatformMenu::items`] counts them.
    ChoosesMenuItem(usize),
    /// It presses the alert's button at this place.
    PressesAlertButton(usize),
    /// It chooses nothing, such as a press that has not let go, or one on a greyed item, on a disabled
    /// button or on a line that opens a submenu.
    Nothing,
}

/// The controls the app describes, with the open menu and the open alert of the platform's after them, described as the
/// kit describes its own, so that a script reads and names either in the same words. A submenu's items lie in the line
/// that opens it, open or not, a row of buttons is a group of items, each reading the picture and the word it shows, and
/// none has a place on the screen, since only the platform knows it.
pub fn with_shown_by_platform(
    described: ControlDescriptions,
    menu: Option<&PlatformMenu>,
    alert: Option<&PlatformAlert>,
) -> ControlDescriptions {
    with_platform_alert(with_platform_menu(described, menu), alert)
}

fn with_platform_menu(
    mut described: ControlDescriptions,
    menu: Option<&PlatformMenu>,
) -> ControlDescriptions {
    if let Some(menu) = menu {
        let id = ControlId::new(PLATFORM_MENU, 0);
        let corner = match menu.anchor {
            MenuAnchor::Control { rect, .. } => rect.origin,
            MenuAnchor::Point(point) | MenuAnchor::PointOverText(point) => point,
        };
        let nowhere = Rect::new(corner, Size::new(0.0, 0.0));
        described.push(control(id, None, Role::Menu, &menu.label, nowhere));
        let mut next = NextParts {
            item: 1,
            submenu_line: FIRST_SUBMENU_LINE,
            button_row: FIRST_BUTTON_ROW,
        };
        describe_entries(&menu.entries, id, nowhere, &mut next, &mut described);
    }
    described
}

/// What `step` does on the open menu, alert or day picker of the platform's, or `None` when it is no press on an item,
/// a button or a day of it.
pub fn step_on_shown_by_platform(
    step: &DescribedStep,
    described: &[ControlDescription],
) -> Option<StepOnShownByPlatform> {
    let (name, chooses): (&ControlName, bool) = match step {
        DescribedStep::Mouse(pointer_step, name) => (
            name,
            !matches!(pointer_step, PointerStep::Move | PointerStep::Press),
        ),
        DescribedStep::Tap(name) => (name, true),
        DescribedStep::FingerDown(name) => (name, false),
        _ => return None,
    };
    let control = one_control(described, name).ok()?;
    if let Some(place) = place_of_alert_button(control) {
        let disabled = control.states.contains(ControlState::Disabled);
        return Some(if disabled || !chooses {
            StepOnShownByPlatform::Nothing
        } else {
            StepOnShownByPlatform::PressesAlertButton(place)
        });
    }
    if control.id.control != PLATFORM_MENU || control.role != Role::MenuItem {
        return None;
    }
    let greyed = control.states.contains(ControlState::Disabled);
    if control.id.part >= FIRST_SUBMENU_LINE || greyed || !chooses {
        return Some(StepOnShownByPlatform::Nothing);
    }
    let place = usize::try_from(control.id.part - 1).ok()?;
    Some(StepOnShownByPlatform::ChoosesMenuItem(place))
}

struct NextParts {
    item: u64,
    submenu_line: u64,
    button_row: u64,
}

impl NextParts {
    fn describe_item(
        &mut self,
        item: &PlatformMenuItem,
        value: Option<String>,
        parent: ControlId,
        nowhere: Rect,
    ) -> ControlDescription {
        let id = ControlId::new(PLATFORM_MENU, self.item);
        self.item += 1;
        ControlDescription {
            value,
            states: states_of_item(item),
            ..control(id, Some(parent), Role::MenuItem, &item.label, nowhere)
        }
    }
}

fn button_words(button: &PlatformMenuButton) -> String {
    let picture = match button.item.picture {
        Some(MenuPicture::Plus) => "plus",
        Some(MenuPicture::Pencil) => "pencil",
        Some(MenuPicture::TrashCan) => "trash can",
        None => return button.short_label.clone(),
    };
    format!("{picture} over {}", button.short_label)
}

fn describe_entries(
    entries: &[PlatformMenuEntry],
    parent: ControlId,
    nowhere: Rect,
    next: &mut NextParts,
    described: &mut ControlDescriptions,
) {
    for entry in entries {
        match entry {
            PlatformMenuEntry::Item(item) => {
                let value = item.second_line.clone();
                described.push(next.describe_item(item, value, parent, nowhere));
            }
            PlatformMenuEntry::Submenu { label, entries } => {
                let id = ControlId::new(PLATFORM_MENU, next.submenu_line);
                next.submenu_line += 1;
                described.push(control(id, Some(parent), Role::MenuItem, label, nowhere));
                describe_entries(entries, id, nowhere, next, described);
            }
            PlatformMenuEntry::ButtonRow(buttons) => {
                let id = ControlId::new(PLATFORM_MENU, next.button_row);
                next.button_row += 1;
                described.push(control(id, Some(parent), Role::Group, BUTTON_ROW, nowhere));
                for button in buttons {
                    let value = Some(button_words(button));
                    described.push(next.describe_item(&button.item, value, id, nowhere));
                }
            }
            PlatformMenuEntry::Separator => {}
        }
    }
}

const fn states_of_item(item: &PlatformMenuItem) -> ControlStates {
    ControlStates::NONE
        .with_if(ControlState::Disabled, !item.enabled)
        .with_if(ControlState::On, item.checked)
        .with_if(ControlState::Destructive, item.destructive)
}

pub fn control(
    id: ControlId,
    parent: Option<ControlId>,
    role: Role,
    label: &str,
    rect: Rect,
) -> ControlDescription {
    ControlDescription {
        id,
        parent,
        role,
        label: label.to_owned(),
        value: None,
        rect,
        states: ControlStates::NONE,
        place_in_set: None,
        steps: None,
        problem: None,
    }
}
