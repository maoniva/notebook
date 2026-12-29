use geometry::Rect;

use crate::SheetArea;

/// The name of a scroller, which the app chooses, such as `notebook` or `toolbar row`. The host keeps one platform
/// scroller for each name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScrollerName(pub &'static str);

/// The one axis a scroller scrolls along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollAxis {
    /// Up and down.
    Vertical,
    /// Sideways.
    Horizontal,
}

/// Whether a scroller shows a scroll bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollBar {
    /// The platform's own bar, following the person's setting for when it shows. On iOS the bar of a
    /// scroller that scrolls up and down lies at the right edge of its region, also where that edge is beside the app
    /// area and the bar cannot be seen. A host without scrollers shows none.
    Shown,
    /// None.
    Hidden,
}

/// How the host applies a change of a scroller's offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollerMove {
    /// At once, without stopping a drag or momentum in progress: the platform scroller's motion carries on from the
    /// new offset.
    KeepMotion,
    /// Animated, in the platform's own way.
    Animate,
    /// At once, stopping any motion.
    Jump,
}

/// A region of the app area that scrolls along one axis, described whole.
///
/// A scroller whose region lies wholly inside the region of one set before it, which still lives, is that one's
/// child: a gesture that starts on the child across the child's axis goes to the parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroller {
    /// Its name.
    pub name: ScrollerName,
    /// The axis it scrolls along.
    pub axis: ScrollAxis,
    /// Where it lies in the app area, and takes the gestures that start there. It may reach past the app area's edges,
    /// as the notebook's does while a phone's note list pushes the notebook view aside.
    pub region: Rect,
    /// The full length that scrolls, along its axis. In the sheet area it holds what is covered of the region's foot
    /// too, so that the content's end can come above it: the host adds no inset of its own.
    pub extent: f64,
    /// How far it is moved from its start.
    pub scroller_offset: f64,
    /// Whether it shows a scroll bar.
    pub scroll_bar: ScrollBar,
    /// How the host applies a change of the offset. A change of the region, the extent or the bar alone moves
    /// nothing.
    pub moved: ScrollerMove,
}

impl Scroller {
    /// Whether it scrolls what the platform sheet holds, and not what the app area does.
    #[must_use]
    pub const fn lies_in_sheet_area(&self) -> bool {
        SheetArea::is_place_of(self.region.origin)
    }
}
