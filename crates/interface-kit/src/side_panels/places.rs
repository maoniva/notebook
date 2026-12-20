use geometry::{Rect, Scale, Size};
use host_contract::{PointerEvent, WindowGrowth};

use crate::Theme;

/// One of the two sidebars beside the middle part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarSide {
    /// The sidebar at the left edge.
    Left,
    /// The sidebar at the right edge.
    Right,
}

/// Which sidebars are open: where each is going, not how far it has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct OpenSidebars {
    /// Whether the left sidebar is open.
    pub left: bool,
    /// Whether the right sidebar is open.
    pub right: bool,
}

/// How wide each sidebar is when open, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarWidths {
    /// The left sidebar's width.
    pub left: f32,
    /// The right sidebar's width.
    pub right: f32,
}

/// The least and the most a sidebar may be dragged to, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarWidthRange {
    /// The least width.
    pub least: f32,
    /// The most width.
    pub most: f32,
}

/// The lengths the side panels keep to, in pixels, which their user chooses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePanelsSizes {
    /// The widths the left sidebar may be dragged between.
    pub left: SidebarWidthRange,
    /// The widths the right sidebar may be dragged between.
    pub right: SidebarWidthRange,
    /// The widest the middle part is laid out.
    pub middle_widest: f32,
    /// The least width the middle part asks the window to keep for it.
    pub middle_least: f32,
    /// The least height it asks the window to keep.
    pub least_height: f32,
}

/// The room the side panels have, and what the host can do about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePanelsRoom {
    /// The app area's size.
    pub area: Size,
    /// Whether the host can widen its window, and on which side.
    pub window_growth: WindowGrowth,
    /// Whether the person asked for less motion, so that a sidebar opens and closes at once.
    pub reduce_motion: bool,
    /// Where the platform draws the window's own buttons over the area. The left sidebar's button sits beside them, and
    /// the right one's as far from the right edge as they are from the left.
    pub window_buttons: Option<Rect>,
    /// The screen's density, to whose device pixels a sidebar's shown edge is rounded on each frame.
    pub scale: Scale,
}

/// Where one sidebar lies at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarPlace {
    /// The part of the app area it covers now; empty when it is closed.
    pub shown: Rect,
    /// Where its content is laid out, at its whole width, of which `shown` is what shows.
    pub content: Rect,
    /// How far open it is, from 0, closed, to 1, open.
    pub progress: f32,
}

impl SidebarPlace {
    /// Whether any of it shows: it is open, or opening or closing past the first thousandth of the way and shown at
    /// least a device pixel wide.
    #[must_use]
    pub fn shows(&self) -> bool {
        f64::from(self.progress) > SHOWN_PROGRESS && self.shown.size.width > 0.0
    }
}

/// Where each part lies at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarPlaces {
    /// The left sidebar.
    pub left: SidebarPlace,
    /// The middle part: the whole height, at the width it is laid out at.
    pub middle: Rect,
    /// The right sidebar.
    pub right: SidebarPlace,
}

impl SidebarPlaces {
    /// Whether the part of the left or the right sidebar that shows holds `point`.
    #[must_use]
    pub fn a_sidebar_shows_at(&self, point: geometry::Point) -> bool {
        self.left.shown.contains(point) || self.right.shown.contains(point)
    }
}

pub const SHOWN_PROGRESS: f64 = 0.001;

/// How the side panels start: still, with `open` already open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePanelsStart {
    /// The sidebars that are open.
    pub open: OpenSidebars,
    /// How wide each is when open, which is kept to its range.
    pub widths: SidebarWidths,
    /// The room they have.
    pub room: SidePanelsRoom,
    /// The theme that times and draws them.
    pub theme: Theme,
}

/// What the side panels did with a sideways swipe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidePanelsSwipe {
    /// They took it as theirs.
    pub taken: bool,
    /// It ended, or a wheel stepped, leaving these sidebars open, which the user applies with
    /// [`SidePanelsPlace::set_open`](crate::SidePanelsPlace::set_open).
    pub settled_open: Option<OpenSidebars>,
}

/// What the side panels view sends of a pointer event a sidebar's inner edge was given, once it has done its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePanelsEdgePointer {
    /// The event.
    pub pointer: PointerEvent,
    /// The pointer is over an edge that drags, or drags one, so that it takes the shape for resizing sideways.
    pub over_edge: bool,
    /// It dragged a sidebar to another width, for the user to save.
    pub set_a_width: bool,
}
