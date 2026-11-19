use std::time::Duration;

use geometry::Point;
use host_contract::HostTime;
use notebook_model::BlockId;

/// How long a finger holds a list marker before its list item lifts.
pub const LIST_DRAG_HOLD: Duration = Duration::from_millis(400);

/// How far a finger holding a list marker may move before the hold is up, in pixels. Further, the touch is a
/// scroll or another of the platform's gestures, and lifts nothing.
pub const LIST_DRAG_HOLD_SLOP: f32 = 10.0;

/// How a press on a list marker lifts its item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListDragLift {
    /// The pointer moves [`LIST_DRAG_THRESHOLD`](crate::LIST_DRAG_THRESHOLD) from the press, as a mouse does.
    ByMoving,
    /// The pointer holds still for [`LIST_DRAG_HOLD`] from the press at this time, as a finger does.
    ByHolding(HostTime),
}

/// A press on a list marker that arms a list drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListDragPress {
    /// The list item whose list marker is pressed.
    pub item: BlockId,
    /// Where the pointer pressed, in the viewport.
    pub at: Point,
    /// How the press lifts the item.
    pub lift: ListDragLift,
}
