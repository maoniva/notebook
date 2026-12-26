use geometry::{Point, Rect};
use host_contract::{EventOutcome, PointerShape, WindowPlace};
use notebook_model::Time;

use crate::script::block_lines::BlockLine;
use crate::script::drawn_in_steps::DrawnIn;
use crate::script::haptic_steps::PlayedHaptic;
use crate::script::list_drag_steps::ListDragExpectation;
use crate::script::recorded_storage::{SaveAnswer, SentBlockRead};
use crate::script::setting_steps::SettingExpectation;
use crate::script::slot_steps::ExpectedSlot;
use crate::script::steps::{BlockName, PositionName, SavedAnchor};

/// A rectangle of an image drawn at one image pixel per device pixel, from its top left corner, in whole device
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevicePixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A note date as a script expects it drawn: its words and the top left corner of its line in the app area.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedNoteDate {
    pub words: String,
    pub at: Point,
}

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
    NoteDates(Vec<ExpectedNoteDate>),
    FrameLike(String),
    SameFrameDrawnAgain,
    OverSelectionLike(String),
    Slots(Vec<ExpectedSlot>),
    Surfaces(usize),
    Bounce(i32),
    NoDrift,
    Caret(PositionName),
    BlocksLoaded(BlockName, BlockName),
    OnlyBlocksLoaded(BlockName, BlockName),
    NoBlockLoadedTwice,
    AppearanceAsked(host_contract::AppearanceAsked),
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
    FillsDrawn(DrawnFill, Vec<geometry::Rect>),
    NoFillDrawn(DrawnFill),
    DrawnIn(DrawnIn),
    NoteCount(usize),
    PaperInPlaceOfBlocks(u32),
    ListDrag(ListDragExpectation),
    NoteBlockCount(usize, usize),
    Control(&'static str, Option<Rect>),
    ControlInk(&'static str, DevicePixelRect),
    /// The colours of the device pixels the last frame drew in a row from a device pixel rightwards.
    DevicePixels {
        x: u32,
        y: u32,
        colours: Vec<[u8; 3]>,
    },
    NotebookHeight(u64),
    BlocksDrawn,
    Haptics(Vec<PlayedHaptic>),
    DrawnAgain(Vec<String>),
    NoBlockDrawnAgain,
    KeptImagesDrawnOrLetGo(super::kept_image_steps::KeptImagesExpected),
    LayerGroupsCovering(Vec<geometry::Rect>),
    ActionsApplied(Vec<String>),

    Saving(SavingExpectation),
    Setting(SettingExpectation),
    Window(WindowExpectation),
}

impl Expectation {
    pub(super) const fn is_about_layers(&self) -> bool {
        match self {
            Self::LayerGroupsCovering(_) | Self::KeptImagesDrawnOrLetGo(_) => true,
            Self::Frame
            | Self::NoFrame
            | Self::Outcome(_)
            | Self::ViewportOffset(_)
            | Self::TextSize(_)
            | Self::BlockTops(_)
            | Self::ListNumbers(_)
            | Self::NoteDates(_)
            | Self::FrameLike(_)
            | Self::SameFrameDrawnAgain
            | Self::OverSelectionLike(_)
            | Self::Slots(_)
            | Self::Surfaces(_)
            | Self::Bounce(_)
            | Self::NoDrift
            | Self::Caret(_)
            | Self::BlocksLoaded(..)
            | Self::OnlyBlocksLoaded(..)
            | Self::NoBlockLoadedTwice
            | Self::AppearanceAsked(_)
            | Self::Selection { .. }
            | Self::CaretDrawn(_)
            | Self::PointerShape(_)
            | Self::NoteBlocks { .. }
            | Self::NoteBlockIds { .. }
            | Self::ComposingRange(_)
            | Self::InputText(_)
            | Self::CaretRectAnswered { .. }
            | Self::SelectionRectsAnswered(_)
            | Self::FillsDrawn(..)
            | Self::NoFillDrawn(_)
            | Self::DrawnIn(_)
            | Self::NoteCount(_)
            | Self::PaperInPlaceOfBlocks(_)
            | Self::ListDrag(_)
            | Self::NoteBlockCount(..)
            | Self::Control(..)
            | Self::ControlInk(..)
            | Self::DevicePixels { .. }
            | Self::NotebookHeight(_)
            | Self::BlocksDrawn
            | Self::Haptics(_)
            | Self::DrawnAgain(_)
            | Self::NoBlockDrawnAgain
            | Self::ActionsApplied(_)
            | Self::Saving(_)
            | Self::Setting(_)
            | Self::Window(_) => false,
        }
    }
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
    LibraryNotebooks(Vec<(String, u64)>),
}

/// An expectation about the window's place.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowExpectation {
    WindowOpens(Option<WindowPlace>),
    SavedWindowPlace(Option<WindowPlace>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawnFill {
    Selection,
    FoundWord,
}
