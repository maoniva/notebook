use std::fmt;
use std::time::Duration;

use geometry::{Size, Vector};
use host_contract::{EventOutcome, ScrollDelta, ScrollPhase, ScrollReason, ScrollerMotion};

use crate::script::words::{Values, Word, match_phrase};

/// One line of a script after its scene: input to the app, or an expectation of what it did.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Refresh,
    ForceFrame,
    Scroll(ScrollDelta),
    Fingers { phase: ScrollPhase, pixels: f32 },
    MoveScroller { offset: f64, motion: ScrollerMotion },
    AppArea(Size),
    Wait(Duration),
    RepeatUntilNoFrame(Vec<Step>),
    ExpectFrame,
    ExpectNoFrame,
    ExpectOutcome(EventOutcome),
    ExpectViewportOffset(u64),
    ExpectBlockTops(Vec<u64>),
    ExpectListNumbers(Vec<u32>),
    ExpectFrameLike(String),
    ExpectScrollerMoves(Vec<ScrollerMove>),
    ExpectNoDrift,
}

/// A move of the host's scroller that the app asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollerMove {
    pub offset: f64,
    pub extent: f64,
    pub reason: ScrollReason,
}

impl fmt::Display for ScrollerMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = REASONS
            .iter()
            .find(|(_, reason)| *reason == self.reason)
            .map_or("an unknown reason", |(words, _)| words);
        write!(f, "{} of {} for {reason}", self.offset, self.extent)
    }
}

type ReadStep = fn(&mut Values) -> Result<Step, String>;

const STEPS: &[(&str, ReadStep)] = &[
    ("refresh", |_| Ok(Step::Refresh)),
    ("force frame", |_| Ok(Step::ForceFrame)),
    ("scroll", read_scroll),
    ("fingers down", |_| {
        Ok(Step::Fingers {
            phase: ScrollPhase::FingerStart,
            pixels: 0.0,
        })
    }),
    ("fingers move", read_fingers_move),
    ("fingers up", |_| {
        Ok(Step::Fingers {
            phase: ScrollPhase::FingerEnd,
            pixels: 0.0,
        })
    }),
    ("move scroller to", read_scroller_move),
    ("app area", |values| {
        Ok(Step::AppArea(app_area_size(values)?))
    }),
    ("wait", read_wait),
    ("repeat until no frame", read_repeat),
    ("expect frame", |_| Ok(Step::ExpectFrame)),
    ("expect no frame", |_| Ok(Step::ExpectNoFrame)),
    ("expect handled", |_| {
        Ok(Step::ExpectOutcome(EventOutcome::Handled))
    }),
    ("expect ignored", |_| {
        Ok(Step::ExpectOutcome(EventOutcome::Ignored))
    }),
    ("expect viewport offset", |values| {
        Ok(Step::ExpectViewportOffset(
            values.number("a whole number of pixels")?,
        ))
    }),
    ("expect block tops", read_block_tops),
    ("expect list numbers", read_list_numbers),
    ("expect frame like", |values| {
        Ok(Step::ExpectFrameLike(
            values.word("the name of a stored image")?.text.clone(),
        ))
    }),
    ("expect scroller moves", read_scroller_moves),
    ("expect no drift", |_| Ok(Step::ExpectNoDrift)),
];

type ScrollDistance = fn(f32) -> ScrollDelta;

const SCROLL_UNITS: &[(&str, ScrollDistance)] = &[
    ("lines", |lines| ScrollDelta::Lines(Vector::new(0.0, lines))),
    ("pixels", |pixels| {
        ScrollDelta::Pixels(Vector::new(0.0, pixels))
    }),
];

const DIRECTIONS: &[(&str, f32)] = &[("up", -1.0), ("down", 1.0)];

const MOTIONS: &[(&str, ScrollerMotion)] = &[
    ("dragging", ScrollerMotion::Dragging),
    ("decelerating", ScrollerMotion::Decelerating),
    ("animating", ScrollerMotion::Animating),
    ("settled", ScrollerMotion::Settled),
];

const REASONS: &[(&str, ScrollReason)] = &[
    ("jump", ScrollReason::Jump),
    ("reveal", ScrollReason::Reveal),
    ("keep anchor", ScrollReason::KeepAnchor),
];

/// The step that `words` spell, or `None` if they begin no step.
pub fn read_step(words: &[Word]) -> Option<Result<Step, String>> {
    let (read, rest) = match_phrase(STEPS, words)?;
    let mut values = Values::new(rest);
    Some(read(&mut values).and_then(|step| values.end().map(|()| step)))
}

/// A size written as `<width> by <height>`.
pub fn app_area_size(values: &mut Values) -> Result<Size, String> {
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    Ok(Size::new(width, height))
}

fn read_scroll(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    let delta = values.one_of("lines or pixels", SCROLL_UNITS)?;
    let direction = values.one_of("up or down", DIRECTIONS)?;
    Ok(Step::Scroll(delta(distance * direction)))
}

fn read_fingers_move(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    values.exactly("pixels")?;
    let direction = values.one_of("up or down", DIRECTIONS)?;
    Ok(Step::Fingers {
        phase: ScrollPhase::FingerMove,
        pixels: distance * direction,
    })
}

fn read_scroller_move(values: &mut Values) -> Result<Step, String> {
    let offset = values.number("an offset in pixels")?;
    let motion = values.one_of("dragging, decelerating, animating or settled", MOTIONS)?;
    Ok(Step::MoveScroller { offset, motion })
}

fn read_wait(values: &mut Values) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    values.exactly("ms")?;
    Ok(Step::Wait(Duration::from_millis(millis)))
}

fn read_repeat(values: &mut Values) -> Result<Step, String> {
    let rest = values.rest();
    let mut parts = rest.split(|word| !word.quoted && word.text == ",");
    if parts.next().is_none_or(|before| !before.is_empty()) {
        return Err("expected a comma, then the steps to repeat".to_owned());
    }
    let mut steps = Vec::new();
    for step_words in parts {
        let step = read_step(step_words).unwrap_or_else(|| {
            Err(format!(
                "expected a step to repeat, but found \"{}\"",
                step_words
                    .iter()
                    .map(|word| word.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            ))
        })?;
        if matches!(step, Step::RepeatUntilNoFrame(_)) {
            return Err("a repeat cannot hold another repeat".to_owned());
        }
        steps.push(step);
    }
    if !steps.contains(&Step::Refresh) {
        return Err("the steps to repeat need a refresh, or the repeat never ends".to_owned());
    }
    Ok(Step::RepeatUntilNoFrame(steps))
}

fn read_block_tops(values: &mut Values) -> Result<Step, String> {
    let mut block_tops = vec![values.number("a block top")?];
    while !values.rest_is_empty() {
        block_tops.push(values.number("a block top")?);
    }
    Ok(Step::ExpectBlockTops(block_tops))
}

fn read_list_numbers(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::ExpectListNumbers(Vec::new()));
    }
    let mut list_numbers = vec![values.number("a list number")?];
    while !values.rest_is_empty() {
        list_numbers.push(values.number("a list number")?);
    }
    Ok(Step::ExpectListNumbers(list_numbers))
}

fn read_scroller_moves(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::ExpectScrollerMoves(Vec::new()));
    }
    let mut moves = Vec::new();
    for move_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut move_values = Values::new(move_words);
        let offset = move_values.number("an offset in pixels")?;
        move_values.exactly("of")?;
        let extent = move_values.number("an extent in pixels")?;
        move_values.exactly("for")?;
        let reason = move_values.one_of("jump, reveal or keep anchor", REASONS)?;
        move_values.end()?;
        moves.push(ScrollerMove {
            offset,
            extent,
            reason,
        });
    }
    Ok(Step::ExpectScrollerMoves(moves))
}
