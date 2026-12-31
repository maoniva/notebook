use std::fmt;
use std::time::Duration;

use geometry::{Point, Vector};
use host_contract::{
    HitKind, InputChanges, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase, TextInputRequest,
};

use crate::script::contest_steps::{
    ContestStep, read_contest_outcome, read_platform_gesture, read_undecided_contest,
};
use crate::script::steps::{DIRECTIONS, ReadStep, Step};
use crate::script::words::{Values, point};

/// A step about fingers on the screen, what lies under a point and the requests the app makes of text input.
#[derive(Clone, Debug, PartialEq)]
pub enum TouchStep {
    Finger {
        finger: Finger,
        phase: PointerPhase,
        at: Point,
        told_late_by: Duration,
    },
    Tap(Point),
    Pan {
        at: Point,
        movement: Vector,
    },
    ExpectHitKind(Point, HitKind),
    ExpectBarePaper(Point, bool),
    ExpectTextInputRequests(Vec<String>),
    Contest(ContestStep),
}

/// Which of two fingers a step moves: each has a pointer of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finger {
    First,
    Second,
}

impl Finger {
    /// The pointer the finger moves.
    pub const fn pointer(self) -> PointerId {
        match self {
            Self::First => PointerId(1),
            Self::Second => PointerId(2),
        }
    }
}

/// What the finger of `pointer` did at `position`, `told_late_by` before the app is told of it.
pub fn finger_event(
    pointer: PointerId,
    phase: PointerPhase,
    position: Point,
    told_late_by: Duration,
) -> PointerEvent {
    PointerEvent {
        pointer,
        kind: PointerKind::Finger,
        phase,
        position,
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by,
    }
}

/// The steps about fingers and text input requests, read beside the others.
pub const TOUCH_STEPS: &[(&str, ReadStep)] = &[
    ("finger down at", |values| {
        finger(values, Finger::First, PointerPhase::Down)
    }),
    ("finger moves to", |values| {
        finger(values, Finger::First, PointerPhase::Move)
    }),
    ("finger up at", |values| {
        finger(values, Finger::First, PointerPhase::Up)
    }),
    ("finger cancelled at", |values| {
        finger(values, Finger::First, PointerPhase::Cancel)
    }),
    ("second finger down at", |values| {
        finger(values, Finger::Second, PointerPhase::Down)
    }),
    ("second finger moves to", |values| {
        finger(values, Finger::Second, PointerPhase::Move)
    }),
    ("second finger up at", |values| {
        finger(values, Finger::Second, PointerPhase::Up)
    }),
    ("finger pans", read_finger_pans),
    ("tap at", |values| {
        Ok(Step::Touch(TouchStep::Tap(point(values)?)))
    }),
    ("expect hit kind at", |values| {
        let at = point(values)?;
        let kind = values.one_of("text, control or background", HIT_KINDS)?;
        Ok(Step::Touch(TouchStep::ExpectHitKind(at, kind)))
    }),
    ("expect bare paper at", |values| {
        Ok(Step::Touch(TouchStep::ExpectBarePaper(
            point(values)?,
            true,
        )))
    }),
    ("expect no bare paper at", |values| {
        Ok(Step::Touch(TouchStep::ExpectBarePaper(
            point(values)?,
            false,
        )))
    }),
    ("expect touch won by", read_contest_outcome),
    ("expect touch undecided between", read_undecided_contest),
    ("platform takes part with", read_platform_gesture),
    (
        "expect text input requests",
        read_expect_text_input_requests,
    ),
];

const HIT_KINDS: &[(&str, HitKind)] = &[
    ("text", HitKind::Text),
    ("text-taking-taps", HitKind::TextTakingTaps),
    ("selection-handle", HitKind::SelectionHandle),
    ("control", HitKind::Control),
    ("control-letting-pans", HitKind::ControlLettingPans),
    ("toolbar", HitKind::Toolbar),
    ("keeps-pans", HitKind::KeepsPans),
    ("background", HitKind::Background),
];

fn finger(values: &mut Values, finger: Finger, phase: PointerPhase) -> Result<Step, String> {
    Ok(Step::Touch(TouchStep::Finger {
        finger,
        phase,
        at: point(values)?,
        told_late_by: read_told_late_by(values)?,
    }))
}

fn read_told_late_by(values: &mut Values) -> Result<Duration, String> {
    if !values.next_is("told") {
        return Ok(Duration::ZERO);
    }
    values.exactly("told")?;
    let milliseconds = values.number("a whole number of milliseconds")?;
    values.exactly("ms")?;
    values.exactly("late")?;
    Ok(Duration::from_millis(milliseconds))
}

fn read_finger_pans(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    values.exactly("pixels")?;
    let direction = values.one_of("up, down, left or right", DIRECTIONS)?;
    values.exactly("at")?;
    Ok(Step::Touch(TouchStep::Pan {
        at: point(values)?,
        movement: Vector::new(direction.x * distance, direction.y * distance),
    }))
}

fn read_expect_text_input_requests(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Touch(TouchStep::ExpectTextInputRequests(Vec::new())));
    }
    let mut requests = Vec::new();
    for request_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let words: Vec<&str> = request_words
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        requests.push(written_text_input_request(&words)?);
    }
    Ok(Step::Touch(TouchStep::ExpectTextInputRequests(requests)))
}

fn written_text_input_request(words: &[&str]) -> Result<String, String> {
    match words {
        ["start" | "stop"] | ["end", "composing"] | ["raise", "keyboard"] => Ok(words.join(" ")),
        ["changed", parts @ ..] if !parts.is_empty() => {
            let mut changes = InputChanges::default();
            for (index, part) in parts.iter().enumerate() {
                let wanted = if index % 2 == 0 { None } else { Some("and") };
                match (wanted, *part) {
                    (Some(and), word) if word == and => {}
                    (None, "text") => changes.text = true,
                    (None, "selection") => changes.selection = true,
                    (None, "geometry") => changes.geometry = true,
                    _ => {
                        return Err(format!(
                            "expected what changed: text, selection or geometry joined by \"and\", but found \"{}\"",
                            words.join(" ")
                        ));
                    }
                }
            }
            Ok(WrittenTextInputRequest(&TextInputRequest::Changed(changes)).to_string())
        }
        _ => Err(format!(
            "expected a text input request: start, stop, end composing, raise keyboard or changed, but found \"{}\"",
            words.join(" ")
        )),
    }
}

/// A text input request written as a script writes it.
pub struct WrittenTextInputRequest<'a>(pub &'a TextInputRequest);

impl fmt::Display for WrittenTextInputRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            TextInputRequest::Start { .. } => write!(f, "start"),
            TextInputRequest::Stop => write!(f, "stop"),
            TextInputRequest::EndComposing => write!(f, "end composing"),
            TextInputRequest::RaiseKeyboard => write!(f, "raise keyboard"),
            TextInputRequest::Changed(changes) => {
                let parts: Vec<&str> = [
                    (changes.text, "text"),
                    (changes.selection, "selection"),
                    (changes.geometry, "geometry"),
                ]
                .into_iter()
                .filter_map(|(changed, part)| changed.then_some(part))
                .collect();
                write!(f, "changed {}", parts.join(" and "))
            }
        }
    }
}
