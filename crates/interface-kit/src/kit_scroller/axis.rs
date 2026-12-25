use std::ops::Range;

use geometry::{Point, Rect, Size, Vector, pixels_from_f64};
use host_contract::ScrollAxis;

/// The parts of points, sizes and moves along a scroller's axis.
pub trait AlongAxis {
    /// How far along the axis the point is.
    fn of_point(self, point: Point) -> f32;
    /// How long the size is along the axis.
    fn of_size(self, size: Size) -> f32;
    /// The move of `distance` along the axis and none across it.
    fn move_along(self, distance: f32) -> Vector;
    /// The rectangle made longer along the axis than any place in the app area, and as wide across it as it was.
    fn endless_along(self, rect: Rect) -> Rect;
    /// The axis across this one.
    fn across(self) -> Self;
    /// The rectangle between the two ends of `ends` along the axis, and wider across it than any place in the app area.
    fn endless_across(self, ends: Range<f64>) -> Rect;
    /// The move along the axis and across it.
    fn along_and_across(self, delta: Vector) -> (f32, f32);
}

impl AlongAxis for ScrollAxis {
    fn of_point(self, point: Point) -> f32 {
        match self {
            Self::Horizontal => point.x,
            Self::Vertical => point.y,
        }
    }

    fn of_size(self, size: Size) -> f32 {
        match self {
            Self::Horizontal => size.width,
            Self::Vertical => size.height,
        }
    }

    fn move_along(self, distance: f32) -> Vector {
        match self {
            Self::Horizontal => Vector::new(distance, 0.0),
            Self::Vertical => Vector::new(0.0, distance),
        }
    }

    fn endless_along(self, rect: Rect) -> Rect {
        let start = -f32::MAX / 2.0;
        match self {
            Self::Horizontal => Rect::new(
                Point::new(start, rect.origin.y),
                Size::new(f32::MAX, rect.size.height),
            ),
            Self::Vertical => Rect::new(
                Point::new(rect.origin.x, start),
                Size::new(rect.size.width, f32::MAX),
            ),
        }
    }

    fn across(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    fn endless_across(self, ends: Range<f64>) -> Rect {
        let start = pixels_from_f64(ends.start);
        let length = pixels_from_f64(ends.end - ends.start);
        self.across().endless_along(match self {
            Self::Horizontal => Rect::new(Point::new(start, 0.0), Size::new(length, 0.0)),
            Self::Vertical => Rect::new(Point::new(0.0, start), Size::new(0.0, length)),
        })
    }

    fn along_and_across(self, delta: Vector) -> (f32, f32) {
        match self {
            Self::Horizontal => (delta.x, delta.y),
            Self::Vertical => (delta.y, delta.x),
        }
    }
}
