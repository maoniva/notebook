use geometry::{Point, Rect};
use host_contract::{EventOutcome, PointerShape, WindowPlace};
use notebook_model::Time;

use crate::script::block_lines::BlockLine;
use crate::script::haptic_steps::PlayedHaptic;
use crate::script::list_drag_steps::ListDragExpectation;
use crate::script::recorded_storage::{SaveAnswer, SentBlockRead};
use crate::script::steps::{BlockName, PositionName, SavedAnchor, ScrollerMove};

/// An expectation of what the app did.
#[derive(Clone, Debug, PartialEq)]
pub enum Expectation {
    Frame,
    NoFrame,
    Outcome(EventOutcome),
    ViewportOffset(u64),
    TextSize(u16),
    BlockTops(Vec<u64>),
    ListNumbers(Vec<u32>),
    FrameLike(String),
    ScrollerMoves(Vec<ScrollerMove>),
    ScrollerAt {
        offset: f64,
        extent: f64,
    },
    Bounce(i32),
    NoDrift,
    Caret(PositionName),
    BlocksLoaded(BlockName, BlockName),
    OnlyBlocksLoaded(BlockName, BlockName),
    Selection {
        anchor: PositionName,
        head: PositionName,
    },
    CaretDrawn(Option<Point>),
    PointerShape(PointerShape),
    NoteBlocks {
        note: usize,
        blocks: Vec<BlockLine>,
    },
    NoteBlockIds {
        note: usize,
        ids: Vec<String>,
    },
    ComposingRange(Option<host_contract::InputRange>),
    InputText(String),
    CaretRectAnswered {
        offset: host_contract::InputOffset,
        rect: geometry::Rect,
    },
    SelectionRectsAnswered(Vec<geometry::Rect>),
    NoteCount(usize),
    PaperInPlaceOfBlocks(u32),
    ListDrag(ListDragExpectation),
    NoteBlockCount(usize, usize),
    Control(&'static str, Option<Rect>),
    NotebookHeight(u64),
    BlocksDrawn,
    Haptics(Vec<PlayedHaptic>),

    Saving(SavingExpectation),
    Window(WindowExpectation),
}

/// An expectation about saving and the library file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavingExpectation {
    SaveAnswers(Vec<SaveAnswer>),
    BlockReads(Vec<SentBlockRead>),
    WindowCloses(bool),
    NoteModified { note: usize, time: Time },
    ViewportAnchor(SavedAnchor),
    NoteCreated { note: usize, time: Time },
    NotebookName(String),
}

/// An expectation about the window's place.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowExpectation {
    WindowOpens(Option<WindowPlace>),
    SavedWindowPlace(Option<WindowPlace>),
}
