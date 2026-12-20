use drawing::{Path, PathStep};
use geometry::{Point, Rect, Vector};

const REACH_ALONG_AN_EDGE: f32 = 1.528_664_8;

/// The outline of `rect` with continuous corners of `radius`, as `UIKit` draws them, whose bend comes on little by
/// little along each edge.
///
/// The curve is the one `PaintCode` measured
/// (<https://www.paintcodeapp.com/news/code-for-ios-7-rounded-rectangles>). Each corner reaches further along its
/// edges than the radius, so the radius is limited to what lets two corners meet at the middle of the shorter side.
/// A radius, a width or a height below zero gives square corners.
#[must_use]
pub fn continuous_corner_path(rect: Rect, radius: f32) -> Path {
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let limit = rect.size.width.min(rect.size.height) / 2.0 / REACH_ALONG_AN_EDGE;
    let radius = radius.min(limit).max(0.0);
    let (leftwards, rightwards) = (Vector::new(-radius, 0.0), Vector::new(radius, 0.0));
    let (upwards, downwards) = (Vector::new(0.0, -radius), Vector::new(0.0, radius));
    let clockwise_from_the_top_right = [
        Corner {
            at: Point::new(right, top),
            back_along_the_edge_before: leftwards,
            on_along_the_edge_after: downwards,
        },
        Corner {
            at: Point::new(right, bottom),
            back_along_the_edge_before: upwards,
            on_along_the_edge_after: leftwards,
        },
        Corner {
            at: Point::new(left, bottom),
            back_along_the_edge_before: rightwards,
            on_along_the_edge_after: upwards,
        },
        Corner {
            at: Point::new(left, top),
            back_along_the_edge_before: downwards,
            on_along_the_edge_after: rightwards,
        },
    ];
    let start = Point::new(radius.mul_add(REACH_ALONG_AN_EDGE, left), top);
    let mut steps = vec![PathStep::MoveTo(start)];
    for corner in clockwise_from_the_top_right {
        steps.extend(corner.steps());
    }
    Path::new(steps)
}

struct Corner {
    at: Point,
    back_along_the_edge_before: Vector,
    on_along_the_edge_after: Vector,
}

impl Corner {
    fn steps(&self) -> [PathStep; 5] {
        [
            PathStep::LineTo(self.point(REACH_ALONG_AN_EDGE, 0.0)),
            PathStep::CubicTo(
                self.point(1.088_493, 0.0),
                self.point(0.868_407, 0.0),
                self.point(0.669_934, 0.065_496),
            ),
            PathStep::LineTo(self.point(0.631_494, 0.074_911)),
            PathStep::CubicTo(
                self.point(0.372_824, 0.169_059),
                self.point(0.169_06, 0.372_824),
                self.point(0.074_911, 0.631_494),
            ),
            PathStep::CubicTo(
                self.point(0.0, 0.868_407),
                self.point(0.0, 1.088_493),
                self.point(0.0, REACH_ALONG_AN_EDGE),
            ),
        ]
    }

    fn point(&self, radii_back: f32, radii_on: f32) -> Point {
        let (back, on) = (
            self.back_along_the_edge_before,
            self.on_along_the_edge_after,
        );
        self.at.moved_by(Vector::new(
            back.x.mul_add(radii_back, on.x * radii_on),
            back.y.mul_add(radii_back, on.y * radii_on),
        ))
    }
}
