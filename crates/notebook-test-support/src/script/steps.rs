use std::fmt;
use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    EventOutcome, Lifecycle, PointerShape, ScrollDelta, ScrollPhase, ScrollReason, ScrollerMotion,
    WindowPlace,
};

use notebook_editor::ActionRow;

use crate::script::block_lines::{BlockLine, quoted, read_expect_note};
use crate::script::input_method_steps::{
    InputMethodInput, read_composes, read_deletes, read_expect_composing_range, read_replaces,
};
use crate::script::pointer_place::{CONTROL_STEPS, PointerPlace, PointerStep, action_row};
use crate::script::recorded_storage::SaveAnswer;
use crate::script::saving_steps::{SAVING_STEPS, saved_anchor};
use crate::script::window_steps::{WINDOW_STEPS, app_area_size};
use crate::script::words::{Values, Word, match_phrase};
use notebook_model::Time;

/// One line of a script after its scene: input to the app, or an expectation of what it did.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Refresh,
    ForceFrame,
    Scroll(ScrollDelta),
    Fingers {
        phase: ScrollPhase,
        pixels: f32,
    },
    MoveScroller {
        offset: f64,
        motion: ScrollerMotion,
    },
    MoveScrollerBy {
        distance: f64,
        motion: ScrollerMotion,
    },
    AppArea(Size),
    Wait(Duration),
    RepeatUntilNoFrame(Vec<Self>),
    Pointer(PointerStep, PointerPlace),
    WindowFocus(bool),
    LaunchAgain(Option<SavedAnchor>),
    PressKeysFor(&'static ActionRow),
    Type(String),
    InputMethodCommits(String),
    InputMethod(InputMethodInput),
    ExpectFrame,
    ExpectNoFrame,
    ExpectOutcome(EventOutcome),
    ExpectViewportOffset(u64),
    ExpectTextSize(u16),
    ExpectBlockTops(Vec<u64>),
    ExpectListNumbers(Vec<u32>),
    ExpectFrameLike(String),
    ExpectScrollerMoves(Vec<ScrollerMove>),
    ExpectScrollerAt {
        offset: f64,
        extent: f64,
    },
    ExpectBounce(i32),
    ExpectNoDrift,
    ExpectCaret(PositionName),
    ExpectBlocksLoaded(BlockName, BlockName),
    ExpectOnlyBlocksLoaded(BlockName, BlockName),
    ExpectSelection {
        anchor: PositionName,
        head: PositionName,
    },
    ExpectCaretDrawn(Option<Point>),
    ExpectPointerShape(PointerShape),
    ExpectNoteBlocks {
        note: usize,
        blocks: Vec<BlockLine>,
    },
    ExpectNoteBlockIds {
        note: usize,
        ids: Vec<String>,
    },
    ExpectComposingRange(Option<host_contract::InputRange>),
    ExpectInputText(String),
    ExpectNoteCount(usize),
    Lifecycle(Lifecycle),
    RefuseSaves(bool),
    StorageTakesTime(Duration),
    ExpectSaveAnswers(Vec<SaveAnswer>),
    ExpectWindowCloses(bool),
    ExpectNoteModified {
        note: usize,
        time: Time,
    },
    ExpectViewportAnchor(SavedAnchor),
    PlaceWindow(WindowPlace),
    ExpectWindowOpens(Option<WindowPlace>),
    ExpectSavedWindowPlace(Option<WindowPlace>),
    ExpectNoteCreated {
        note: usize,
        time: Time,
    },
    ExpectNotebookName(String),
    ExpectBlocksDrawnAt(Vec<i64>),
    ExpectLiftedItemDrawnAt(Option<Point>),
}

/// A block of the script's library, by the number of its note in the notebook and its number in the note, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockName {
    pub note: usize,
    pub block: usize,
}

impl fmt::Display for BlockName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "note {} block {}", self.note, self.block)
    }
}

/// A text position of the script's library: a block by its name, and a text offset in UTF-8 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositionName {
    pub block: BlockName,
    pub offset: usize,
}

impl fmt::Display for PositionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} offset {}", self.block, self.offset)
    }
}

/// A viewport anchor saved in the library file between two launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedAnchor {
    pub block: BlockName,
    pub distance_below_viewport_top: i32,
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

pub type ReadStep = fn(&mut Values) -> Result<Step, String>;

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
    ("move scroller by", read_scroller_move_by),
    ("app area", |values| {
        Ok(Step::AppArea(app_area_size(values)?))
    }),
    ("wait", read_wait),
    ("repeat until no frame", read_repeat),
    ("move pointer to", |values| {
        Ok(Step::Pointer(
            PointerStep::Move,
            PointerPlace::At(point(values)?),
        ))
    }),
    ("press at", |values| {
        Ok(Step::Pointer(
            PointerStep::Press,
            PointerPlace::At(point(values)?),
        ))
    }),
    ("release at", |values| {
        Ok(Step::Pointer(
            PointerStep::Release,
            PointerPlace::At(point(values)?),
        ))
    }),
    ("click at", |values| {
        Ok(Step::Pointer(
            PointerStep::Click,
            PointerPlace::At(point(values)?),
        ))
    }),
    ("shift click at", |values| {
        Ok(Step::Pointer(
            PointerStep::ShiftClick,
            PointerPlace::At(point(values)?),
        ))
    }),
    ("window gains focus", |_| Ok(Step::WindowFocus(true))),
    ("window loses focus", |_| Ok(Step::WindowFocus(false))),
    ("launch again", read_launch_again),
    ("press keys for", read_press_keys_for),
    ("type", |values| Ok(Step::Type(quoted(values)?))),
    ("input method commits", |values| {
        Ok(Step::InputMethodCommits(quoted(values)?))
    }),
    ("input method composes", read_composes),
    ("input method ends composing", |_| {
        Ok(Step::InputMethod(InputMethodInput::EndsComposing))
    }),
    ("input method deletes", read_deletes),
    ("input method replaces", read_replaces),
    ("expect composing range", read_expect_composing_range),
    ("expect no composing range", |_| {
        Ok(Step::ExpectComposingRange(None))
    }),
    ("expect input text", |values| {
        Ok(Step::ExpectInputText(quoted(values)?))
    }),
    ("expect note", read_expect_note),
    ("expect note count", |values| {
        Ok(Step::ExpectNoteCount(values.number("how many notes")?))
    }),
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
    ("expect scroller at", read_scroller_at),
    ("expect bounce", |values| {
        Ok(Step::ExpectBounce(
            values.number("a whole number of pixels")?,
        ))
    }),
    ("expect no drift", |_| Ok(Step::ExpectNoDrift)),
    ("expect caret at", |values| {
        Ok(Step::ExpectCaret(position_name(values)?))
    }),
    ("expect selection from", read_expect_selection),
    ("expect blocks loaded from", read_expect_blocks_loaded),
    ("expect caret drawn at", |values| {
        Ok(Step::ExpectCaretDrawn(Some(point(values)?)))
    }),
    ("expect blocks drawn at", read_blocks_drawn_at),
    ("expect lifted item drawn at", |values| {
        Ok(Step::ExpectLiftedItemDrawnAt(Some(point(values)?)))
    }),
    ("expect no lifted item", |_| {
        Ok(Step::ExpectLiftedItemDrawnAt(None))
    }),
    ("expect no caret drawn", |_| {
        Ok(Step::ExpectCaretDrawn(None))
    }),
    ("expect pointer shape", |values| {
        Ok(Step::ExpectPointerShape(values.one_of(
            "arrow, text, hand, grab or grabbing",
            POINTER_SHAPES,
        )?))
    }),
];

/// The words for each pointer shape.
pub const POINTER_SHAPES: &[(&str, PointerShape)] = &[
    ("arrow", PointerShape::Arrow),
    ("text", PointerShape::Text),
    ("hand", PointerShape::Hand),
    ("grab", PointerShape::Grab),
    ("grabbing", PointerShape::Grabbing),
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
    let (read, rest) = match_phrase(STEPS, words)
        .or_else(|| match_phrase(SAVING_STEPS, words))
        .or_else(|| match_phrase(CONTROL_STEPS, words))
        .or_else(|| match_phrase(WINDOW_STEPS, words))?;
    let mut values = Values::new(rest);
    Some(read(&mut values).and_then(|step| values.end().map(|()| step)))
}

fn point(values: &mut Values) -> Result<Point, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    Ok(Point::new(x, y))
}

pub fn block_name(values: &mut Values) -> Result<BlockName, String> {
    values.exactly("note")?;
    let note = values.number("a note's number, from 1")?;
    values.exactly("block")?;
    let block = values.number("a block's number in its note, from 1")?;
    Ok(BlockName { note, block })
}

fn position_name(values: &mut Values) -> Result<PositionName, String> {
    let block = block_name(values)?;
    values.exactly("offset")?;
    let offset = values.number("a text offset in bytes")?;
    Ok(PositionName { block, offset })
}

fn read_expect_selection(values: &mut Values) -> Result<Step, String> {
    let anchor = position_name(values)?;
    values.exactly("to")?;
    let head = position_name(values)?;
    Ok(Step::ExpectSelection { anchor, head })
}

fn read_expect_blocks_loaded(values: &mut Values) -> Result<Step, String> {
    let first = block_name(values)?;
    values.exactly("to")?;
    let last = block_name(values)?;
    if !values.next_is("and") {
        return Ok(Step::ExpectBlocksLoaded(first, last));
    }
    for word in ["and", "no", "others"] {
        values.exactly(word)?;
    }
    Ok(Step::ExpectOnlyBlocksLoaded(first, last))
}

fn read_press_keys_for(values: &mut Values) -> Result<Step, String> {
    action_row(values).map(Step::PressKeysFor)
}

fn read_launch_again(values: &mut Values) -> Result<Step, String> {
    if values.rest_is_empty() {
        return Ok(Step::LaunchAgain(None));
    }
    for word in ["with", "the", "viewport", "anchor", "saved", "at"] {
        values.exactly(word)?;
    }
    Ok(Step::LaunchAgain(Some(saved_anchor(values)?)))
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

fn read_scroller_move_by(values: &mut Values) -> Result<Step, String> {
    let distance = values.number("a distance in pixels")?;
    let motion = values.one_of("dragging, decelerating, animating or settled", MOTIONS)?;
    Ok(Step::MoveScrollerBy { distance, motion })
}

fn read_scroller_at(values: &mut Values) -> Result<Step, String> {
    let offset = values.number("an offset in pixels")?;
    values.exactly("of")?;
    let extent = values.number("an extent in pixels")?;
    Ok(Step::ExpectScrollerAt { offset, extent })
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

fn read_blocks_drawn_at(values: &mut Values) -> Result<Step, String> {
    let mut tops = vec![values.number("a y in pixels")?];
    while !values.rest_is_empty() {
        tops.push(values.number("a y in pixels")?);
    }
    Ok(Step::ExpectBlocksDrawnAt(tops))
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
