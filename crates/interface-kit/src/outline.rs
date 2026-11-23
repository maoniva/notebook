use drawing::{Path, PathStep};
use geometry::{Point, Rect, Size};

/// How far along a quarter circle's tangent a cubic curve's control point sits, as a share of its radius, so that
/// the curve follows the circle.
pub const QUARTER_CIRCLE_CONTROL: f32 = 0.552_284_8;

pub fn inset(rect: Rect, by: f32) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + by, rect.origin.y + by),
        Size::new(
            by.mul_add(-2.0, rect.size.width),
            by.mul_add(-2.0, rect.size.height),
        ),
    )
}

/// The outline of `rect` with its corners rounded to quarter circles of `radius`, for a pen to follow.
#[must_use]
pub fn rounded_path(rect: Rect, radius: f32) -> Path {
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let pull = radius * (1.0 - QUARTER_CIRCLE_CONTROL);
    Path::new(vec![
        PathStep::MoveTo(Point::new(left + radius, top)),
        PathStep::LineTo(Point::new(right - radius, top)),
        PathStep::CubicTo(
            Point::new(right - pull, top),
            Point::new(right, top + pull),
            Point::new(right, top + radius),
        ),
        PathStep::LineTo(Point::new(right, bottom - radius)),
        PathStep::CubicTo(
            Point::new(right, bottom - pull),
            Point::new(right - pull, bottom),
            Point::new(right - radius, bottom),
        ),
        PathStep::LineTo(Point::new(left + radius, bottom)),
        PathStep::CubicTo(
            Point::new(left + pull, bottom),
            Point::new(left, bottom - pull),
            Point::new(left, bottom - radius),
        ),
        PathStep::LineTo(Point::new(left, top + radius)),
        PathStep::CubicTo(
            Point::new(left, top + pull),
            Point::new(left + pull, top),
            Point::new(left + radius, top),
        ),
    ])
}
