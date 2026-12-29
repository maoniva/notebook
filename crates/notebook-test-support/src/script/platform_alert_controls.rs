use geometry::{Point, Rect, Size};
use host_contract::{AlertButton, AlertButtonKind, AlertField, PlatformAlert};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

use crate::script::shown_by_platform_controls::control;

const PLATFORM_ALERT: &str = "alert of the platform's";
const MESSAGE_PART: u64 = 1;
const FIELD_PART: u64 = 2;
const FIRST_BUTTON_PART: u64 = 16;
const NOWHERE: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0));

/// The controls `described`, with the open alert of the platform's described after them as the kit describes a dialog of
/// its own, so that a script reads and names either in the same words. None of its parts has a place on the screen, and
/// no button has the focus, since only the platform knows them.
pub fn with_platform_alert(
    mut described: ControlDescriptions,
    alert: Option<&PlatformAlert>,
) -> ControlDescriptions {
    let Some(alert) = alert else {
        return described;
    };
    let id = ControlId::new(PLATFORM_ALERT, 0);
    described.push(ControlDescription {
        states: ControlStates::NONE.with(ControlState::Modal),
        ..control(id, None, Role::Dialog, &alert.title, NOWHERE)
    });
    if let Some(message) = &alert.message {
        described.push(part(MESSAGE_PART, Role::Text, message));
    }
    if let Some(field) = &alert.field {
        described.push(field_described(field));
    }
    for (button, place) in alert.buttons.iter().zip(FIRST_BUTTON_PART..) {
        described.push(ControlDescription {
            states: states_of_button(alert, button),
            ..part(place, Role::Button, &button.label)
        });
    }
    described
}

/// The place among an alert's buttons of the one `control` describes, or `None` for any other control.
pub fn place_of_alert_button(control: &ControlDescription) -> Option<usize> {
    if control.id.control != PLATFORM_ALERT {
        return None;
    }
    let place = control.id.part.checked_sub(FIRST_BUTTON_PART)?;
    usize::try_from(place).ok()
}

fn field_described(field: &AlertField) -> ControlDescription {
    ControlDescription {
        value: Some(field.text.clone()),
        states: ControlStates::NONE.with(ControlState::Focused),
        problem: field.check.problem.clone(),
        ..part(FIELD_PART, Role::TextField, &field.label)
    }
}

fn states_of_button(alert: &PlatformAlert, button: &AlertButton) -> ControlStates {
    let refused = (alert.field.as_ref()).is_some_and(|field| !field.check.accepted);
    ControlStates::NONE
        .with_if(
            ControlState::Disabled,
            button.kind == AlertButtonKind::Default && refused,
        )
        .with_if(
            ControlState::Destructive,
            button.kind == AlertButtonKind::Destructive,
        )
}

fn part(part: u64, role: Role, label: &str) -> ControlDescription {
    let alert = ControlId::new(PLATFORM_ALERT, 0);
    let id = ControlId::new(PLATFORM_ALERT, part);
    control(id, Some(alert), role, label, NOWHERE)
}
