use geometry::{Point, Size, Vector};
use host_contract::ScrollAxis;

/// The parts of points, sizes and moves along a scroll view's axis.
pub trait AlongAxis {
    /// How far along the axis the point is.
    fn of_point(self, point: Point) -> f32;
    /// How long the size is along the axis.
    fn of_size(self, size: Size) -> f32;
    /// The move along the axis and across it.
    fn along_and_across(self, delta: Vector) -> (f32, f32);
    /// The point moved back along the axis by `distance`.
    fn moved_back(self, point: Point, distance: f32) -> Point;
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

    fn along_and_across(self, delta: Vector) -> (f32, f32) {
        match self {
            Self::Horizontal => (delta.x, delta.y),
            Self::Vertical => (delta.y, delta.x),
        }
    }

    fn moved_back(self, point: Point, distance: f32) -> Point {
        match self {
            Self::Horizontal => Point::new(point.x - distance, point.y),
            Self::Vertical => Point::new(point.x, point.y - distance),
        }
    }
}
