use std::time::Duration;

use geometry::{Point, Rect};
use host_contract::{EventOutcome, PointerPhase};
use interface_kit::{
    CONTROL_STATES, ControlDescription, ControlDescriptions, ControlState, DescribesControls,
    ValueSteps,
};

use super::ScriptRun;
use crate::script::described_steps::{
    ControlName, DescribedExpectation, DescribedStep, HeldControl, role_word, state_word,
};
use crate::script::focus_ring_checks::{check_focus_drawn, check_focus_not_drawn};
use crate::script::pointer_place::PointerPlace;
use crate::script::shown_by_platform_controls::{
    StepOnShownByPlatform, step_on_shown_by_platform, with_shown_by_platform,
};
use crate::script::steps::{InputStep, Step};
use crate::script::touch_steps::{Finger, TouchStep};

impl ScriptRun {
    pub(super) fn take_described_step(&mut self, step: &DescribedStep) -> Result<(), String> {
        let descriptions = self.described_controls();
        let described = descriptions.as_slice();
        if let Some(on_shown) = step_on_shown_by_platform(step, described) {
            return self.take_step_on_shown_by_platform(on_shown);
        }
        match step {
            DescribedStep::Mouse(..) | DescribedStep::Tap(_) | DescribedStep::FingerDown(_) => {
                let at_its_place = self.described_step_at_its_place(step)?;
                self.take_one_uncounted(&at_its_place)
            }
            DescribedStep::Expect(expectation) => check_described(described, expectation),
            DescribedStep::ExpectFocusDrawn(name) => check_focus_drawn(
                described,
                name,
                self.host.last_frame(),
                self.appearance_drawn_in(),
            ),
            DescribedStep::ExpectFocusNotDrawn(name) => {
                check_focus_not_drawn(described, name, self.host.last_frame())
            }
            DescribedStep::ExpectFieldSelection { anchor, head } => {
                let selection = (self.host.platform_alert_field_selection())
                    .or_else(|| self.host.app().dialog_field_selection());
                check_field_selection(selection, *anchor, *head)
            }
        }
    }

    fn described_controls(&self) -> ControlDescriptions {
        with_shown_by_platform(
            self.host.app().control_descriptions(),
            self.host.platform_menu(),
            self.host.platform_alert(),
        )
    }

    fn take_step_on_shown_by_platform(
        &mut self,
        step: StepOnShownByPlatform,
    ) -> Result<(), String> {
        self.last_outcome = Some(match step {
            StepOnShownByPlatform::ChoosesMenuItem(place) => {
                self.host.choose_platform_menu_item(place)?
            }
            StepOnShownByPlatform::PressesAlertButton(place) => {
                self.host.press_platform_alert_button(place)?
            }
            StepOnShownByPlatform::Nothing => EventOutcome::Handled,
        });
        Ok(())
    }

    pub(super) fn described_step_at_its_place(&self, step: &DescribedStep) -> Result<Step, String> {
        let descriptions = self.described_controls();
        let described = descriptions.as_slice();
        if step_on_shown_by_platform(step, described).is_some() {
            return Ok(Step::Described(step.clone()));
        }
        let middle = |name: &ControlName| middle_of(one_control(described, name)?, name);
        Ok(match step {
            DescribedStep::Mouse(pointer_step, name) => {
                let at = PointerPlace::At(middle(name)?);
                Step::Input(InputStep::Pointer(*pointer_step, at))
            }
            DescribedStep::Tap(name) => Step::Touch(TouchStep::Tap(middle(name)?)),
            DescribedStep::FingerDown(name) => Step::Touch(TouchStep::Finger {
                finger: Finger::First,
                phase: PointerPhase::Down,
                at: middle(name)?,
                told_late_by: Duration::ZERO,
            }),
            DescribedStep::Expect(_)
            | DescribedStep::ExpectFocusDrawn(_)
            | DescribedStep::ExpectFocusNotDrawn(_)
            | DescribedStep::ExpectFieldSelection { .. } => Step::Described(step.clone()),
        })
    }

    pub(super) fn check_every_control_labelled(&self) -> Result<(), String> {
        let descriptions = self.host.app().control_descriptions();
        let Some(first) = descriptions.unlabelled().first() else {
            return Ok(());
        };
        Err(format!(
            "every control has a label, but the app describes the control \"{}\", part {}, with none",
            first.control, first.part
        ))
    }
}

pub(in crate::script) fn check_described(
    described: &[ControlDescription],
    expectation: &DescribedExpectation,
) -> Result<(), String> {
    match expectation {
        DescribedExpectation::At(name, expected) => {
            let rect = one_control(described, name)?.rect;
            if rect == *expected {
                return Ok(());
            }
            Err(format!(
                "expected {name} at {}, but the app describes it at {}",
                rect_words(*expected),
                rect_words(rect)
            ))
        }
        DescribedExpectation::None(name) => check_none(described, name),
        DescribedExpectation::States(name, expected) => {
            let states = states_of(one_control(described, name)?);
            if states == *expected {
                return Ok(());
            }
            Err(format!(
                "expected {name} is {}, but it is {}",
                states_words(expected),
                states_words(&states)
            ))
        }
        DescribedExpectation::Holds(name, expected) => {
            let parent = one_control(described, name)?.id;
            let held: Vec<HeldControl> = described
                .iter()
                .filter(|description| description.parent == Some(parent))
                .map(|description| HeldControl {
                    role: description.role,
                    label: description.label.clone(),
                    states: states_of(description),
                })
                .collect();
            if held == *expected {
                return Ok(());
            }
            Err(format!(
                "expected {name} holds {}, but it holds {}",
                held_words(expected),
                held_words(&held)
            ))
        }
        DescribedExpectation::Reads(..)
        | DescribedExpectation::Counts(..)
        | DescribedExpectation::Steps(..)
        | DescribedExpectation::Problem(..) => check_value(described, expectation),
        DescribedExpectation::FocusOn(name) => check_focus_on(described, name),
    }
}

pub(in crate::script) fn check_focus_on(
    described: &[ControlDescription],
    name: &ControlName,
) -> Result<(), String> {
    let control = one_control(described, name)?;
    if control.states.contains(ControlState::Focused) {
        return Ok(());
    }
    let focused: Vec<String> = described
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| format!("{} \"{}\"", role_word(description.role), description.label))
        .collect();
    Err(format!(
        "expected the focus on {name}, but it is on {}",
        if focused.is_empty() {
            "nothing described".to_owned()
        } else {
            focused.join(", ")
        }
    ))
}

pub(in crate::script) fn check_field_selection(
    selection: Option<host_contract::InputSelection>,
    anchor: usize,
    head: usize,
) -> Result<(), String> {
    let Some(selection) = selection else {
        return Err(format!(
            "expected the field selection {anchor} to {head}, but no text field has the focus"
        ));
    };
    if (selection.anchor.0, selection.head.0) == (anchor, head) {
        return Ok(());
    }
    Err(format!(
        "expected the field selection {anchor} to {head}, but it is {} to {}",
        selection.anchor.0, selection.head.0
    ))
}

fn check_value(
    described: &[ControlDescription],
    expectation: &DescribedExpectation,
) -> Result<(), String> {
    match expectation {
        DescribedExpectation::Reads(name, expected) => {
            let value = &one_control(described, name)?.value;
            if value == expected {
                return Ok(());
            }
            Err(format!(
                "expected {name} reads {}, but it reads {}",
                value_words(expected.as_deref()),
                value_words(value.as_deref())
            ))
        }
        DescribedExpectation::Counts(name, expected) => {
            let list = one_control(described, name)?.id;
            let count = described
                .iter()
                .filter(|description| description.parent == Some(list))
                .find_map(|description| description.place_in_set)
                .map_or(0, |place| place.count);
            if count == *expected {
                return Ok(());
            }
            Err(format!(
                "expected {name} counts {expected} rows, but it counts {count}"
            ))
        }
        DescribedExpectation::Steps(name, expected) => {
            let steps = one_control(described, name)?.steps;
            if steps == Some(*expected) {
                return Ok(());
            }
            Err(format!(
                "expected {name} steps {}, but it steps {}",
                steps_words(Some(*expected)),
                steps_words(steps)
            ))
        }
        DescribedExpectation::Problem(name, expected) => {
            let problem = &one_control(described, name)?.problem;
            if problem == expected {
                return Ok(());
            }
            let said = |problem: Option<&str>| {
                problem.map_or_else(
                    || "no problem".to_owned(),
                    |problem| format!("the problem \"{problem}\""),
                )
            };
            Err(format!(
                "expected {name} has {}, but it has {}",
                said(expected.as_deref()),
                said(problem.as_deref())
            ))
        }
        _ => Ok(()),
    }
}

const fn steps_words(steps: Option<ValueSteps>) -> &'static str {
    match steps {
        Some(ValueSteps {
            up: true,
            down: true,
        }) => "up and down",
        Some(ValueSteps { up: true, .. }) => "up",
        Some(ValueSteps { down: true, .. }) => "down",
        Some(_) | None => "neither way",
    }
}

fn value_words(value: Option<&str>) -> String {
    value.map_or_else(|| "nothing".to_owned(), |value| format!("\"{value}\""))
}

fn matching<'d>(
    described: &'d [ControlDescription],
    name: &ControlName,
) -> Result<Vec<&'d ControlDescription>, String> {
    let inside = name
        .inside
        .as_deref()
        .map(|inside| one_control(described, inside))
        .transpose()?;
    let modal = described.iter().find(|description| {
        description.role == interface_kit::Role::Dialog
            && description.states.contains(ControlState::Modal)
    });
    let found = described
        .iter()
        .filter(|description| {
            modal.is_none_or(|dialog| {
                description.id == dialog.id || is_inside(described, description, dialog)
            })
        })
        .filter(|description| {
            description.role == name.role
                && name
                    .label
                    .as_ref()
                    .is_none_or(|label| *label == description.label)
                && inside.is_none_or(|inside| is_inside(described, description, inside))
        })
        .enumerate()
        .filter(|(index, description)| {
            name.number.is_none_or(|number| {
                description
                    .place_in_set
                    .map_or(index + 1 == number, |place| place.number == number)
            })
        })
        .map(|(_, description)| description)
        .collect();
    Ok(found)
}

pub(in crate::script) fn one_control<'d>(
    described: &'d [ControlDescription],
    name: &ControlName,
) -> Result<&'d ControlDescription, String> {
    let found = matching(described, name)?;
    match found.as_slice() {
        [one] => Ok(one),
        [] => {
            let of_role: Vec<String> = described
                .iter()
                .filter(|description| description.role == name.role)
                .map(|description| format!("\"{}\"", description.label))
                .collect();
            Err(if of_role.is_empty() {
                format!(
                    "expected {name}, but the app describes no {}",
                    role_word(name.role)
                )
            } else {
                format!(
                    "expected {name}, but the app describes none; it describes {} {}",
                    role_word(name.role),
                    of_role.join(", ")
                )
            })
        }
        several => Err(format!(
            "expected one {name}, but the app describes {}, at {}",
            several.len(),
            several
                .iter()
                .map(|description| rect_words(description.rect))
                .collect::<Vec<_>>()
                .join("; ")
        )),
    }
}

fn check_none(described: &[ControlDescription], name: &ControlName) -> Result<(), String> {
    let Ok(found) = matching(described, name) else {
        return Ok(());
    };
    found.first().map_or(Ok(()), |description| {
        Err(format!(
            "expected no {name}, but the app describes one at {}",
            rect_words(description.rect)
        ))
    })
}

fn is_inside(
    described: &[ControlDescription],
    description: &ControlDescription,
    outer: &ControlDescription,
) -> bool {
    let mut parent = description.parent;
    while let Some(id) = parent {
        if id == outer.id {
            return true;
        }
        parent = described
            .iter()
            .find(|candidate| candidate.id == id)
            .and_then(|candidate| candidate.parent);
    }
    false
}

pub(in crate::script) fn middle_of(
    description: &ControlDescription,
    name: &ControlName,
) -> Result<Point, String> {
    let rect = description.rect;
    if rect.size.width <= 0.0 || rect.size.height <= 0.0 {
        return Err(format!(
            "expected to press {name}, but none of it shows: the app describes it at {}",
            rect_words(rect)
        ));
    }
    Ok(Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    ))
}

pub(in crate::script) fn states_of(description: &ControlDescription) -> Vec<ControlState> {
    CONTROL_STATES
        .into_iter()
        .filter(|&state| description.states.contains(state))
        .collect()
}

fn states_words(states: &[ControlState]) -> String {
    if states.is_empty() {
        return "plain".to_owned();
    }
    states
        .iter()
        .map(|&state| state_word(state))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(in crate::script) fn held_words(held: &[HeldControl]) -> String {
    if held.is_empty() {
        return "nothing".to_owned();
    }
    held.iter()
        .map(|control| {
            let mut words = format!("{} \"{}\"", role_word(control.role), control.label);
            for &state in &control.states {
                words.push(' ');
                words.push_str(state_word(state));
            }
            words
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(in crate::script) fn rect_words(rect: Rect) -> String {
    format!(
        "{} {}, {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}
