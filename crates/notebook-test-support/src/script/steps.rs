use std::fmt;
use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    Appearance, EventOutcome, KeyEvent, Lifecycle, PointerShape, ScrollDelta, ScrollPhase,
    WindowPlace,
};

use notebook_editor::ActionRow;

use crate::script::block_lines::{quoted, read_expect_note};
use crate::script::clipboard_steps::{CLIPBOARD_STEPS, ClipboardStep};
use crate::script::described_steps::{
    DESCRIBED_STEPS, DescribedStep, read_move_pointer_to_control,
};
use crate::script::drawn_again_steps::DRAWN_AGAIN_STEPS;
use crate::script::drawn_frames::DRAWN_STEPS;
use crate::script::drawn_in_steps::DRAWN_IN_STEPS;
use crate::script::haptic_steps::HAPTIC_STEPS;
use crate::script::input_method_steps::{
    InputMethodInput, read_composes, read_deletes, read_expect_caret_rect_answered,
    read_expect_composing_range, read_expect_fills_drawn, read_expect_selection_rects_answered,
    read_replaces,
};
use crate::script::list_drag_steps::LIST_DRAG_STEPS;
use crate::script::menu_bar_steps::{MENU_BAR_STEPS, MenuBarStep};
use crate::script::mouse_leave_and_cancel_steps::{
    MOUSE_LEAVE_AND_CANCEL_STEPS, MouseLeaveOrCancel,
};
use crate::script::pointer_place::{CONTROL_STEPS, PointerPlace, PointerStep, action_row};
use crate::script::repeat_steps::{read_repeat, read_repeat_rounds};
use crate::script::saving_steps::{SAVING_STEPS, StorageStep, saved_anchor};
use crate::script::scroller_steps::{SCROLLER_STEPS, ScrollerStep};
use crate::script::sidebar_steps::{SIDEBAR_STEPS, SidebarStep};
use crate::script::slot_steps::SLOT_STEPS;
use crate::script::sync_steps::{SYNC_STEPS, SyncStep};
use crate::script::toolbar_steps::{TOOLBAR_STEPS, ToolbarStep};
use crate::script::touch_steps::{TOUCH_STEPS, TouchStep};
use crate::script::window_steps::{WINDOW_STEPS, app_area_size};
use crate::script::words::{Values, Word, match_phrase, point};

pub use crate::script::expectations::{
    DrawnFill, Expectation, SavingExpectation, WindowExpectation,
};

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
    /// A step about the host's named scrollers: a move or an expectation.
    Scroller(ScrollerStep),
    /// A step about the sidebars and the window's room for them: input or an expectation.
    Sidebar(SidebarStep),
    /// A step about the menu bar: choosing an item, or what its menus hold.
    MenuBar(MenuBarStep),
    /// A step that names a control by its role and label: input or an expectation.
    Described(DescribedStep),
    /// Steps taken again and again until a refresh among them draws no frame.
    RepeatUntilNoFrame(Vec<Self>),
    /// A step about sync, or of a script of several devices.
    Sync(SyncStep),
    /// A step taken on one device of a script of several devices.
    On {
        /// The device's name, as the scene's `devices` line gives it.
        device: String,
        /// The step.
        step: Box<Self>,
    },
    /// Steps taken again and again, a number of rounds.
    RepeatRounds(u32, Vec<Self>),
}

impl Step {
    /// Whether only the test host can take the step: one that tells the app what a real platform decides itself, the
    /// platform's appearance, how far its window can grow, its menu bar, when its own gestures drag the selection, and
    /// a remote change from a scripted sync engine; or a mouse's leave of the window or its cancel, which the Linux
    /// host does not pass on from winit and no driven window has a call for.
    pub fn only_the_test_host_takes(&self) -> bool {
        match self {
            Self::Input(InputStep::Appearance(_) | InputStep::MouseLeaveOrCancel(..))
            | Self::Sidebar(SidebarStep::WindowGrowth(_) | SidebarStep::WidestAppArea(_))
            | Self::MenuBar(MenuBarStep::Choose(_))
            | Self::Toolbar(ToolbarStep::PlatformDragsSelection { .. })
            | Self::Sync(SyncStep::RemoteChangePutsText { .. } | SyncStep::EngineSendsStatus(_)) => {
                true
            }
            Self::RepeatUntilNoFrame(steps) | Self::RepeatRounds(_, steps) => {
                steps.iter().any(Self::only_the_test_host_takes)
            }
            Self::On { step, .. } => step.only_the_test_host_takes(),
            _ => false,
        }
    }
}

/// A step of input to the app.
#[derive(Clone, Debug, PartialEq)]
pub enum InputStep {
    Refresh,
    ForceFrame,
    Scroll {
        delta: ScrollDelta,
        at: Option<Point>,
    },
    Fingers {
        phase: ScrollPhase,
        pixels: Vector,
        at: Option<Point>,
    },
    AppArea(Size),
    Wait(Duration),
    Pointer(PointerStep, PointerPlace),
    MouseLeaveOrCancel(MouseLeaveOrCancel, Point),
    WindowFocus(bool),
    Appearance(Appearance),
    LaunchAgain(Option<SavedAnchor>),
    PressKeysFor(&'static ActionRow),
    PressKey(KeyEvent),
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

pub type ReadStep = fn(&mut Values) -> Result<Step, String>;

const STEPS: &[(&str, ReadStep)] = &[
    ("refresh", |_| Ok(Step::Input(InputStep::Refresh))),
    ("force frame", |_| Ok(Step::Input(InputStep::ForceFrame))),
    ("scroll", read_scroll),
    ("fingers down", |values| {
        Ok(Step::Input(InputStep::Fingers {
            phase: ScrollPhase::FingerStart,
            pixels: Vector::new(0.0, 0.0),
            at: at_point(values)?,
        }))
    }),
    ("fingers move", read_fingers_move),
    ("fingers up", |_| {
        Ok(Step::Input(InputStep::Fingers {
            phase: ScrollPhase::FingerEnd,
            pixels: Vector::new(0.0, 0.0),
            at: None,
        }))
    }),
    ("app area", |values| {
        Ok(Step::Input(InputStep::AppArea(app_area_size(values)?)))
    }),
    ("wait", read_wait),
    ("repeat until no frame", read_repeat),
    ("repeat", read_repeat_rounds),
    ("move pointer to", |values| {
        if values
            .peek()
            .is_some_and(|word| word.text.parse::<f32>().is_err())
        {
            return read_move_pointer_to_control(values);
        }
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
    ("right press at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::RightPress,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("right release at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::RightRelease,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("middle press at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::MiddlePress,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("middle release at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::MiddleRelease,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("window gains focus", |_| {
        Ok(Step::Input(InputStep::WindowFocus(true)))
    }),
    ("window loses focus", |_| {
        Ok(Step::Input(InputStep::WindowFocus(false)))
    }),
    ("appearance changes to", |values| {
        let appearance = values.one_of(
            "light or dark",
            &[("light", Appearance::Light), ("dark", Appearance::Dark)],
        )?;
        Ok(Step::Input(InputStep::Appearance(appearance)))
    }),
    ("launch again", read_launch_again),
    ("press keys for", read_press_keys_for),
    ("press key", |values| {
        Ok(Step::Input(InputStep::PressKey(
            crate::script::key_steps::read_key(values)?,
        )))
    }),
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
    ("expect selection drawn", |values| {
        read_expect_fills_drawn(DrawnFill::Selection, values)
    }),
    ("expect no selection drawn", |_| {
        Ok(Step::Expect(Expectation::NoFillDrawn(DrawnFill::Selection)))
    }),
    ("expect found word drawn", |values| {
        read_expect_fills_drawn(DrawnFill::FoundWord, values)
    }),
    ("expect no found word drawn", |_| {
        Ok(Step::Expect(Expectation::NoFillDrawn(DrawnFill::FoundWord)))
    }),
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
    ("expect over the selection like", |values| {
        Ok(Step::Expect(Expectation::OverSelectionLike(
            values.word("the name of a stored image")?.text.clone(),
        )))
    }),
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
    ("expect no block loaded twice", |_| {
        Ok(Step::Expect(Expectation::NoBlockLoadedTwice))
    }),
    ("expect caret drawn at", |values| {
        Ok(Step::Expect(Expectation::CaretDrawn(Some(point(values)?))))
    }),
    ("expect no caret drawn", |_| {
        Ok(Step::Expect(Expectation::CaretDrawn(None)))
    }),
    ("expect pointer shape", |values| {
        Ok(Step::Expect(Expectation::PointerShape(values.one_of(
            "arrow, text, hand, grab, grabbing or resize sideways",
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
    ("resize sideways", PointerShape::ResizeSideways),
];

type ScrollDistance = fn(Vector) -> ScrollDelta;

const SCROLL_UNITS: &[(&str, ScrollDistance)] = &[
    ("lines", ScrollDelta::Lines),
    ("pixels", ScrollDelta::Pixels),
];

/// The directions a step names, each one pixel long.
pub const DIRECTIONS: &[(&str, Vector)] = &[
    ("up", Vector::new(0.0, -1.0)),
    ("down", Vector::new(0.0, 1.0)),
    ("left", Vector::new(-1.0, 0.0)),
    ("right", Vector::new(1.0, 0.0)),
];

/// The step that `words` spell, or `None` if they begin no step.
pub fn read_step(words: &[Word]) -> Option<Result<Step, String>> {
    let tables = [
        SYNC_STEPS,
        LIST_DRAG_STEPS,
        STEPS,
        DRAWN_STEPS,
        DRAWN_AGAIN_STEPS,
        DRAWN_IN_STEPS,
        SAVING_STEPS,
        CLIPBOARD_STEPS,
        CONTROL_STEPS,
        MOUSE_LEAVE_AND_CANCEL_STEPS,
        WINDOW_STEPS,
        TOOLBAR_STEPS,
        SLOT_STEPS,
        HAPTIC_STEPS,
        TOUCH_STEPS,
        SCROLLER_STEPS,
        SIDEBAR_STEPS,
        MENU_BAR_STEPS,
        DESCRIBED_STEPS,
    ];
    let (read, rest) = tables.iter().find_map(|table| match_phrase(table, words))?;
    let mut values = Values::new(rest);
    Some(read(&mut values).and_then(|step| values.end().map(|()| step)))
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
    let direction = values.one_of("up, down, left or right", DIRECTIONS)?;
    Ok(Step::Input(InputStep::Scroll {
        delta: delta(Vector::new(direction.x * distance, direction.y * distance)),
        at: at_point(values)?,
    }))
}

fn read_fingers_move(values: &mut Values) -> Result<Step, String> {
    let distance: f32 = values.number("a number")?;
    values.exactly("pixels")?;
    let direction = values.one_of("up, down, left or right", DIRECTIONS)?;
    Ok(Step::Input(InputStep::Fingers {
        phase: ScrollPhase::FingerMove,
        pixels: Vector::new(direction.x * distance, direction.y * distance),
        at: None,
    }))
}

fn at_point(values: &mut Values) -> Result<Option<Point>, String> {
    if values.rest_is_empty() {
        return Ok(None);
    }
    values.exactly("at")?;
    point(values).map(Some)
}

fn read_wait(values: &mut Values) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    values.exactly("ms")?;
    Ok(Step::Input(InputStep::Wait(Duration::from_millis(millis))))
}
