use geometry::Vector;
use notebook_editing::LoadedRun;
use notebook_model::BlockId;
use notebook_view::NotebookView;

use crate::interface_model::Action;

/// A block a frame draws away from the place layout gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovedBlock {
    /// The block.
    pub block: BlockId,
    /// How far right and down of its place it is drawn, in whole pixels.
    pub moved_by: Vector,
}

/// What a frame draws of a list drag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListDragFrame {
    /// The blocks drawn away from their places, in the order they are drawn: the other blocks of the list, then the
    /// lifted blocks over them.
    pub moved: Vec<MovedBlock>,
    /// The list item lifted, while one is.
    pub lifted_item: Option<BlockId>,
    /// Whether a later frame would draw anything else, so that another frame is wanted.
    pub goes_on: bool,
}

/// What releasing the pointer does to a list drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListDragRelease {
    /// No list marker was pressed.
    NotPressed,
    /// The list marker of the item, which is not a checkbox list item, was pressed and released without lifting it,
    /// which places the caret as a press there does.
    ClickedMarker(BlockId),
    /// The action the release gives: [`Action::ToggleCheckedAt`] for a checkbox list item's list marker pressed and
    /// released without lifting it, and [`Action::DropListItem`] for a lifted item.
    Acts(Action),
}

/// What moving the pointer does to a list drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListDragMove {
    /// No press on a list marker is down, so the move goes on to other gestures.
    NotTaken,
    /// The drag takes the move.
    Taken,
    /// The move lifted the item: [`Action::LiftListItem`].
    Lifted(Action),
}

/// The blocks and the view a list drag follows the pointer over.
#[derive(Debug)]
pub struct ListDragScene<'a> {
    /// The loaded blocks, which the list item lifts from.
    pub run: LoadedRun<'a>,
    /// The notebook view, which places the blocks and scrolls near its edges.
    pub view: &'a mut NotebookView,
    /// How far right one indent puts a block, in pixels.
    pub indent_step: u16,
}
