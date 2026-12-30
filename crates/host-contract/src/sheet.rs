use std::ops::Range;

use drawing::{DisplayList, PlatformViewSlot};
use geometry::{Insets, Point, Rect, Size, Vector};

/// Whether a host shows a sheet of the platform's that holds views of the app's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheets {
    /// It shows none, and the app asks for none.
    NotShown,
    /// It shows one at a time, when the app asks with [`HostRequest::ShowSheet`](crate::HostRequest::ShowSheet).
    Shown,
}

/// The sheet area: the inside of the platform sheet that shows, where the app draws and takes input as in the app area.
///
/// It lies in one plane with the app area, its top left corner at [`Self::CORNER`], so every point, rectangle and
/// region of the contract says by its place alone which area it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetArea {
    /// The size given to the app, which may be more than the height it asked for.
    pub size: Size,
    /// How far in from each edge the platform covers the sheet area or makes it unsafe to use, an on-screen keyboard
    /// raised for text in the sheet included. One raised for text in the app area is told in
    /// [`AppArea::keyboard`](crate::AppArea::keyboard) alone. The app draws there, but nothing a person must reach or
    /// read goes there.
    pub covered: Insets,
}

impl SheetArea {
    /// Where the sheet area's top left corner lies in app area coordinates: below every app area, and too far below
    /// for a finger dragged out of either area to reach the other.
    pub const CORNER: Point = Point::new(0.0, 8192.0);

    /// The rectangle the sheet area takes, in app area coordinates.
    #[must_use]
    pub const fn place(self) -> Rect {
        Rect::new(Self::CORNER, self.size)
    }

    /// From where to where down the sheet area nothing covers it at its top or its foot, in points from its top.
    #[must_use]
    pub fn uncovered_down(self) -> Range<f32> {
        self.covered.top..self.size.height - self.covered.bottom
    }

    /// Where `point` of the sheet area, counted from its top left corner, lies in app area coordinates.
    #[must_use]
    pub const fn in_app_area_coordinates(point: Point) -> Point {
        Point::new(point.x + Self::CORNER.x, point.y + Self::CORNER.y)
    }

    /// Where `point`, in app area coordinates, lies in the sheet area, counted from its top left corner.
    #[must_use]
    pub const fn from_app_area_coordinates(point: Point) -> Point {
        Point::new(point.x - Self::CORNER.x, point.y - Self::CORNER.y)
    }

    /// `slot`, placed in the sheet area in the app area's coordinates, in those of a sheet's display list, whose 0 0 is
    /// the sheet area's top left corner.
    #[must_use]
    pub const fn slot_from_app_area_coordinates(slot: PlatformViewSlot) -> PlatformViewSlot {
        slot.moved_by(Vector::new(-Self::CORNER.x, -Self::CORNER.y))
    }

    /// Whether `point`, in app area coordinates, is one of the sheet area and not of the app area. The sheet area is
    /// taken as reaching down without end, and up as far as half the way to the app area's top, for a finger that has
    /// left it.
    #[must_use]
    pub const fn is_place_of(point: Point) -> bool {
        point.y >= Self::CORNER.y / 2.0
    }
}

/// What a frame draws in the sheet area.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetFrame {
    /// The size of the sheet area it was drawn for.
    pub size: Size,
    /// What to draw, in the sheet area's own coordinates, whose origin is its top left corner. The platform draws the
    /// sheet's background, which shows wherever this draws nothing.
    pub display_list: DisplayList,
}
