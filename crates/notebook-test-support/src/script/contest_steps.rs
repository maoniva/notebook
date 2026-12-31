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
    /// The gesture that won the last touch, if any, the one that runs together with it and won too, those cancelled as
    /// it won or the touch was taken away, and those that may still win beside it.
    ExpectWonBy {
        winner: Option<String>,
        beside: Option<String>,
        cancelled: Vec<String>,
        deciding: Vec<String>,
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
    let beside = gestures_after(values, "beside", |values| Ok(vec![quoted(values)?]))?.pop();
    let cancelled = gestures_after(values, "cancelling", |values| values.list(quoted))?;
    let deciding = gestures_after(values, "leaving", |values| values.list(quoted))?;
    values.end()?;
    Ok(Step::Touch(TouchStep::Contest(ContestStep::ExpectWonBy {
        winner,
        beside,
        cancelled,
        deciding,
    })))
}

fn gestures_after(
    values: &mut Values,
    word: &str,
    read: impl FnOnce(&mut Values) -> Result<Vec<String>, String>,
) -> Result<Vec<String>, String> {
    if !values.next_is(word) {
        return Ok(Vec::new());
    }
    values.exactly(word)?;
    read(values)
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
        ContestStep::ExpectWonBy {
            winner,
            beside,
            cancelled,
            deciding,
        } => check_outcome(
            &outcome_with_the_platform_s(host),
            &TouchOutcome {
                winner: winner.clone(),
                beside: beside.clone(),
                cancelled: cancelled.clone(),
                deciding: deciding.clone(),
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
        beside: of_the_app.beside,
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
    if outcome.winner.is_none() && !outcome.deciding.is_empty() {
        return format!("undecided between {}", named(&outcome.deciding));
    }
    let winner = (outcome.winner.as_ref())
        .map_or_else(|| "none".to_owned(), |winner| format!("\"{winner}\""));
    let beside: Vec<String> = outcome.beside.iter().cloned().collect();
    let others = [
        ("beside", &beside),
        ("cancelling", &outcome.cancelled),
        ("leaving", &outcome.deciding),
    ]
    .into_iter()
    .filter(|(_, gestures)| !gestures.is_empty())
    .map(|(word, gestures)| format!(" {word} {}", named(gestures)))
    .collect::<Vec<_>>()
    .concat();
    format!("won by {winner}{others}")
}
