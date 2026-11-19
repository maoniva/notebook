use geometry::{Point, Rect, Size};
use host_contract::PointerKind;

use crate::list_dragging::LIST_MARKER_REACH;

/// How far left of a list marker, and above it, a finger still takes the marker, in pixels.
///
/// A fingertip covers more than the marker, so a finger takes it from this far to its left over to where the
/// item's text starts, leaving the text to the platform's gestures.
pub const LIST_MARKER_REACH_FOR_FINGER: f32 = 12.0;

/// The part of a list item's block that a press of `pointer` takes as a press on its list marker, given the
/// marker's rectangle and where the item's text starts, both from the block's top left corner.
///
/// A mouse or a pen takes the marker up to [`LIST_MARKER_REACH`] outside it on every side. A finger takes it from
/// [`LIST_MARKER_REACH_FOR_FINGER`] left of it and above it, over to the start of the text, and down to
/// [`LIST_MARKER_REACH`] below it.
#[must_use]
pub fn list_marker_hit_area(marker: Rect, text_left: f32, pointer: PointerKind) -> Rect {
    let bottom = marker.origin.y + marker.size.height + LIST_MARKER_REACH;
    let (left, top, right) = match pointer {
        PointerKind::Finger => (
            marker.origin.x - LIST_MARKER_REACH_FOR_FINGER,
            marker.origin.y - LIST_MARKER_REACH_FOR_FINGER,
            text_left.max(marker.origin.x + marker.size.width),
        ),
        PointerKind::Mouse | PointerKind::Pen => (
            marker.origin.x - LIST_MARKER_REACH,
            marker.origin.y - LIST_MARKER_REACH,
            marker.origin.x + marker.size.width + LIST_MARKER_REACH,
        ),
    };
    Rect::new(Point::new(left, top), Size::new(right - left, bottom - top))
}
