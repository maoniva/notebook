use host_test::{PlatformGesture, TestHost};
use host_test_apps::ControlsApp;
use interface_kit::TouchOutcome;

use crate::script::block_lines::quoted;
use crate::script::drawn_in_steps::read_rect;
use crate::script::steps::Step;
use crate::script::touch_steps::TouchStep;
use crate::script::words::Values;

/// A step about the contest between the gestures of the last touch, the app's and the test host's stand-ins for the
/// platform's.
#[derive(Clone, Debug, PartialEq)]
pub enum ContestStep {
    /// The test host has a stand-in for a gesture of the platform's take part in every touch from here on.
    PlatformTakesPart(PlatformGesture),
    /// The gesture that won the last touch, if any, and those cancelled as it won or the touch was taken away.
    ExpectWonBy {
        winner: Option<String>,
        cancelled: Vec<String>,
    },
    /// The gestures that are still deciding on the last touch.
    ExpectUndecidedBetween(Vec<String>),
}

impl ContestStep {
    pub const fn is_expectation(&self) -> bool {
        match self {
            Self::PlatformTakesPart(_) => false,
            Self::ExpectWonBy { .. } | Self::ExpectUndecidedBetween(_) => true,
        }
    }
}

pub fn read_contest_outcome(values: &mut Values) -> Result<Step, String> {
    let winner = if values.next_is("none") {
        values.exactly("none")?;
        None
    } else {
        Some(quoted(values)?)
    };
    let cancelled = if values.rest_is_empty() {
        Vec::new()
    } else {
        values.exactly("cancelling")?;
        values.list(quoted)?
    };
    Ok(Step::Touch(TouchStep::Contest(ContestStep::ExpectWonBy {
        winner,
        cancelled,
    })))
}

pub fn read_undecided_contest(values: &mut Values) -> Result<Step, String> {
    let deciding = values.list(quoted)?;
    Ok(Step::Touch(TouchStep::Contest(
        ContestStep::ExpectUndecidedBetween(deciding),
    )))
}

pub fn read_platform_gesture(values: &mut Values) -> Result<Step, String> {
    let gesture = match values
        .word("scrolls, a hold in or sideways drags in")?
        .text
        .as_str()
    {
        "scrolls" => PlatformGesture::ScrollerPans,
        "a" => {
            values.exactly("hold")?;
            values.exactly("in")?;
            PlatformGesture::HoldIn(read_rect(values)?)
        }
        "sideways" => {
            values.exactly("drags")?;
            values.exactly("in")?;
            PlatformGesture::SidewaysDragIn(read_rect(values)?)
        }
        other => {
            return Err(format!(
                "expected scrolls, a hold in or sideways drags in, but found \"{other}\""
            ));
        }
    };
    Ok(Step::Touch(TouchStep::Contest(
        ContestStep::PlatformTakesPart(gesture),
    )))
}

pub fn take_contest_step(
    host: &mut TestHost<ControlsApp>,
    step: &ContestStep,
) -> Result<(), String> {
    match step {
        ContestStep::PlatformTakesPart(gesture) => {
            host.let_platform_gesture_take_part(*gesture);
            Ok(())
        }
        ContestStep::ExpectWonBy { winner, cancelled } => check_outcome(
            &outcome_with_the_platform_s(host),
            &TouchOutcome {
                winner: winner.clone(),
                cancelled: cancelled.clone(),
                deciding: Vec::new(),
            },
        ),
        ContestStep::ExpectUndecidedBetween(deciding) => check_outcome(
            &outcome_with_the_platform_s(host),
            &TouchOutcome {
                deciding: deciding.clone(),
                ..TouchOutcome::default()
            },
        ),
    }
}

fn outcome_with_the_platform_s(host: &TestHost<ControlsApp>) -> TouchOutcome {
    let of_the_app = host.app().last_touch().unwrap_or_default();
    let of_the_platform = host.platform_gestures_of_last_touch();
    TouchOutcome {
        winner: of_the_platform.begun.or(of_the_app.winner),
        cancelled: [of_the_app.cancelled, of_the_platform.cancelled].concat(),
        deciding: [of_the_app.deciding, of_the_platform.waiting].concat(),
    }
}

fn check_outcome(found: &TouchOutcome, expected: &TouchOutcome) -> Result<(), String> {
    if found == expected {
        return Ok(());
    }
    Err(format!(
        "expected the touch {}, but it is {}",
        said(expected),
        said(found)
    ))
}

fn said(outcome: &TouchOutcome) -> String {
    let named = |gestures: &[String]| {
        gestures
            .iter()
            .map(|gesture| format!("\"{gesture}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !outcome.deciding.is_empty() {
        return format!("undecided between {}", named(&outcome.deciding));
    }
    let winner = (outcome.winner.as_ref())
        .map_or_else(|| "none".to_owned(), |winner| format!("\"{winner}\""));
    if outcome.cancelled.is_empty() {
        return format!("won by {winner}");
    }
    format!("won by {winner} cancelling {}", named(&outcome.cancelled))
}
