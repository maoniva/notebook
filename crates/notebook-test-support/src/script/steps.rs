use std::fmt;
use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    EventOutcome, Lifecycle, PointerShape, ScrollDelta, ScrollPhase, ScrollReason, ScrollerMotion,
    WindowPlace,
};

use notebook_editor::ActionRow;

use crate::script::block_lines::{quoted, read_expect_note};
use crate::script::clipboard_steps::{CLIPBOARD_STEPS, ClipboardStep};
use crate::script::drawn_frames::DRAWN_STEPS;
use crate::script::haptic_steps::HAPTIC_STEPS;
use crate::script::input_method_steps::{
    InputMethodInput, read_composes, read_deletes, read_expect_caret_rect_answered,
    read_expect_composing_range, read_expect_selection_rects_answered, read_replaces,
};
use crate::script::list_drag_steps::LIST_DRAG_STEPS;
use crate::script::pointer_place::{CONTROL_STEPS, PointerPlace, PointerStep, action_row};
use crate::script::saving_steps::{SAVING_STEPS, StorageStep, saved_anchor};
use crate::script::toolbar_steps::{TOOLBAR_STEPS, ToolbarStep};
use crate::script::touch_steps::{TOUCH_STEPS, TouchStep};
use crate::script::window_steps::{WINDOW_STEPS, app_area_size};
use crate::script::words::{Values, Word, match_phrase};

pub use crate::script::expectations::{Expectation, SavingExpectation, WindowExpectation};

/// One line of a script after its scene.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Input to the app.
    Input(InputStep),
    /// An expectation of what the app did.
    Expect(Expectation),
    /// A step about the toolbar: input or an expectation.
    Toolbar(ToolbarStep),
    /// A step of fingers on the app area: input or an expectation.
    Touch(TouchStep),
    /// A step about the clipboard: input or an expectation.
    Clipboard(ClipboardStep),
    /// Steps taken again and again until a refresh among them draws no frame.
    RepeatUntilNoFrame(Vec<Self>),
}

/// A step of input to the app.
#[derive(Clone, Debug, PartialEq)]
pub enum InputStep {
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
    Pointer(PointerStep, PointerPlace),
    WindowFocus(bool),
    LaunchAgain(Option<SavedAnchor>),
    PressKeysFor(&'static ActionRow),
    Type(String),
    InputMethodCommits(String),
    InputMethod(InputMethodInput),
    Lifecycle(Lifecycle),
    Storage(StorageStep),
    PlaceWindow(WindowPlace),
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
    pub text_offset: usize,
}

impl fmt::Display for PositionName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} offset {}", self.block, self.text_offset)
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
    pub scroller_offset: f64,
    pub extent: f64,
    pub reason: ScrollReason,
}

impl fmt::Display for ScrollerMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = REASONS
            .iter()
            .find(|(_, reason)| *reason == self.reason)
            .map_or("an unknown reason", |(words, _)| words);
        write!(
            f,
            "{} of {} for {reason}",
            self.scroller_offset, self.extent
        )
    }
}

pub type ReadStep = fn(&mut Values) -> Result<Step, String>;

const STEPS: &[(&str, ReadStep)] = &[
    ("refresh", |_| Ok(Step::Input(InputStep::Refresh))),
    ("force frame", |_| Ok(Step::Input(InputStep::ForceFrame))),
    ("scroll", read_scroll),
    ("fingers down", |_| {
        Ok(Step::Input(InputStep::Fingers {
            phase: ScrollPhase::FingerStart,
            pixels: 0.0,
        }))
    }),
    ("fingers move", read_fingers_move),
    ("fingers up", |_| {
        Ok(Step::Input(InputStep::Fingers {
            phase: ScrollPhase::FingerEnd,
            pixels: 0.0,
        }))
    }),
    ("move scroller to", read_scroller_move),
    ("move scroller by", read_scroller_move_by),
    ("app area", |values| {
        Ok(Step::Input(InputStep::AppArea(app_area_size(values)?)))
    }),
    ("wait", read_wait),
    ("repeat until no frame", read_repeat),
    ("move pointer to", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Move,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("press at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Press,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("release at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Release,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("click at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Click,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("shift click at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::ShiftClick,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("right click at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::RightClick,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("window gains focus", |_| {
        Ok(Step::Input(InputStep::WindowFocus(true)))
    }),
    ("window loses focus", |_| {
        Ok(Step::Input(InputStep::WindowFocus(false)))
    }),
    ("launch again", read_launch_again),
    ("press keys for", read_press_keys_for),
    ("type", |values| {
        Ok(Step::Input(InputStep::Type(quoted(values)?)))
    }),
    ("input method commits", |values| {
        Ok(Step::Input(InputStep::InputMethodCommits(quoted(values)?)))
    }),
    ("input method composes", read_composes),
    ("input method ends composing", |_| {
        Ok(Step::Input(InputStep::InputMethod(
            InputMethodInput::EndsComposing,
        )))
    }),
    ("input method deletes", read_deletes),
    ("input method replaces", read_replaces),
    ("expect composing range", read_expect_composing_range),
    ("expect no composing range", |_| {
        Ok(Step::Expect(Expectation::ComposingRange(None)))
    }),
    ("expect input text", |values| {
        Ok(Step::Expect(Expectation::InputText(quoted(values)?)))
    }),
    ("expect caret rect at", read_expect_caret_rect_answered),
    (
        "expect selection rects answered",
        read_expect_selection_rects_answered,
    ),
    ("expect note", read_expect_note),
    ("expect note count", |values| {
        Ok(Step::Expect(Expectation::NoteCount(
            values.number("how many notes")?,
        )))
    }),
    ("expect frame", |_| Ok(Step::Expect(Expectation::Frame))),
    ("expect no frame", |_| {
        Ok(Step::Expect(Expectation::NoFrame))
    }),
    ("expect handled", |_| {
        Ok(Step::Expect(Expectation::Outcome(EventOutcome::Handled)))
    }),
    ("expect ignored", |_| {
        Ok(Step::Expect(Expectation::Outcome(EventOutcome::Ignored)))
    }),
    ("expect viewport offset", |values| {
        Ok(Step::Expect(Expectation::ViewportOffset(
            values.number("a whole number of pixels")?,
        )))
    }),
    ("expect frame like", |values| {
        Ok(Step::Expect(Expectation::FrameLike(
            values.word("the name of a stored image")?.text.clone(),
        )))
    }),
    ("expect scroller moves", read_scroller_moves),
    ("expect scroller at", read_scroller_at),
    ("expect bounce", |values| {
        Ok(Step::Expect(Expectation::Bounce(
            values.number("a whole number of pixels")?,
        )))
    }),
    ("expect no drift", |_| {
        Ok(Step::Expect(Expectation::NoDrift))
    }),
    ("expect caret at", |values| {
        Ok(Step::Expect(Expectation::Caret(position_name(values)?)))
    }),
    ("expect selection from", read_expect_selection),
    ("expect blocks loaded from", read_expect_blocks_loaded),
    ("expect caret drawn at", |values| {
        Ok(Step::Expect(Expectation::CaretDrawn(Some(point(values)?))))
    }),
    ("expect no caret drawn", |_| {
        Ok(Step::Expect(Expectation::CaretDrawn(None)))
    }),
    ("expect pointer shape", |values| {
        Ok(Step::Expect(Expectation::PointerShape(values.one_of(
            "arrow, text, hand, grab or grabbing",
            POINTER_SHAPES,
        )?)))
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
    let tables = [
        LIST_DRAG_STEPS,
        STEPS,
        DRAWN_STEPS,
        SAVING_STEPS,
        CLIPBOARD_STEPS,
        CONTROL_STEPS,
        WINDOW_STEPS,
        TOOLBAR_STEPS,
        HAPTIC_STEPS,
        TOUCH_STEPS,
    ];
    let (read, rest) = tables.iter().find_map(|table| match_phrase(table, words))?;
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
    Ok(PositionName {
        block,
        text_offset: offset,
    })
}

fn read_expect_selection(values: &mut Values) -> Result<Step, String> {
    let anchor = position_name(values)?;
    values.exactly("to")?;
    let head = position_name(values)?;
    Ok(Step::Expect(Expectation::Selection { anchor, head }))
}

fn read_expect_blocks_loaded(values: &mut Values) -> Result<Step, String> {
    let first = block_name(values)?;
    values.exactly("to")?;
    let last = block_name(values)?;
    if !values.next_is("and") {
        return Ok(Step::Expect(Expectation::BlocksLoaded(first, last)));
    }
    for word in ["and", "no", "others"] {
        values.exactly(word)?;
    }
    Ok(Step::Expect(Expectation::OnlyBlocksLoaded(first, last)))
}

fn read_press_keys_for(values: &mut Values) -> Result<Step, String> {
    action_row(values).map(|row| Step::Input(InputStep::PressKeysFor(row)))
}

fn read_launch_again(values: &mut Values) -> Result<Step, String> {
    if values.rest_is_empty() {
        return Ok(Step::Input(InputStep::LaunchAgain(None)));
    }
    for word in ["with", "the", "viewport", "anchor", "saved", "at"] {
        values.exactly(word)?;
    }
    Ok(Step::Input(InputStep::LaunchAgain(Some(saved_anchor(
        values,
    )?))))
}

fn read_scroll(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    let delta = values.one_of("lines or pixels", SCROLL_UNITS)?;
    let direction = values.one_of("up or down", DIRECTIONS)?;
    Ok(Step::Input(InputStep::Scroll(delta(distance * direction))))
}

fn read_fingers_move(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    values.exactly("pixels")?;
    let direction = values.one_of("up or down", DIRECTIONS)?;
    Ok(Step::Input(InputStep::Fingers {
        phase: ScrollPhase::FingerMove,
        pixels: distance * direction,
    }))
}

fn read_scroller_move(values: &mut Values) -> Result<Step, String> {
    let offset = values.number("an offset in pixels")?;
    let motion = values.one_of("dragging, decelerating, animating or settled", MOTIONS)?;
    Ok(Step::Input(InputStep::MoveScroller { offset, motion }))
}

fn read_scroller_move_by(values: &mut Values) -> Result<Step, String> {
    let distance = values.number("a distance in pixels")?;
    let motion = values.one_of("dragging, decelerating, animating or settled", MOTIONS)?;
    Ok(Step::Input(InputStep::MoveScrollerBy { distance, motion }))
}

fn read_scroller_at(values: &mut Values) -> Result<Step, String> {
    let offset = values.number("an offset in pixels")?;
    values.exactly("of")?;
    let extent = values.number("an extent in pixels")?;
    Ok(Step::Expect(Expectation::ScrollerAt { offset, extent }))
}

fn read_wait(values: &mut Values) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    values.exactly("ms")?;
    Ok(Step::Input(InputStep::Wait(Duration::from_millis(millis))))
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
    if !steps.contains(&Step::Input(InputStep::Refresh)) {
        return Err("the steps to repeat need a refresh, or the repeat never ends".to_owned());
    }
    Ok(Step::RepeatUntilNoFrame(steps))
}

fn read_scroller_moves(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::ScrollerMoves(Vec::new())));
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
            scroller_offset: offset,
            extent,
            reason,
        });
    }
    Ok(Step::Expect(Expectation::ScrollerMoves(moves)))
}
