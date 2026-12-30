//! Points, sizes and rectangles, in pixels that do not depend on the screen's density, and the conversions
//! between their numbers, whole ones, opacities and shares.

mod pixels;
mod shares;
mod whole_numbers;

pub use pixels::{
    LARGEST_EXACT_WHOLE_PIXELS, device_pixels_covering, device_pixels_nearest, pixels_from_device,
    pixels_from_f64, pixels_from_whole, pixels_from_whole_i64, pixels_from_whole_u32,
    pixels_on_whole_device_pixels, whole_pixels_as_f64, whole_pixels_at_least,
    whole_pixels_at_most, whole_pixels_at_most_from_zero, whole_pixels_covering,
    whole_pixels_difference, whole_pixels_nearest, whole_pixels_toward_zero, whole_pixels_u16,
};
pub use shares::{WHOLE_SHARE, share_of_the_way, share_of_the_way_in_ten_thousandths};
pub use whole_numbers::{opacity_nearest, whole_count_nearest};

/// A place, measured right and down from an origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// How far right of the origin.
    pub x: f32,
    /// How far below the origin.
    pub y: f32,
}

impl Point {
    /// The point `x` right of and `y` below the origin.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// The point `by` away from this one.
    #[must_use]
    pub const fn moved_by(self, by: Vector) -> Self {
        Self::new(self.x + by.x, self.y + by.y)
    }

    /// How far this point is from `other`, in a straight line.
    #[must_use]
    pub fn distance_to(self, other: Self) -> f32 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    /// The point rounded to the nearest whole device pixel, of which a pixel holds `scale`, halves away from zero.
    #[must_use]
    pub fn rounded_to_device_pixels(self, scale: f32) -> Self {
        Self::new(
            (self.x * scale).round() / scale,
            (self.y * scale).round() / scale,
        )
    }
}

/// A width and a height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

impl Size {
    /// The size `width` wide and `height` tall.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// A rectangle with sides parallel to the axes: its top left corner and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// The top left corner.
    pub origin: Point,
    /// The width and the height.
    pub size: Size,
}

impl Rect {
    /// The rectangle with its top left corner at `origin` and the given size.
    #[must_use]
    pub const fn new(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    /// The same rectangle `by` away.
    #[must_use]
    pub const fn moved_by(self, by: Vector) -> Self {
        Self::new(self.origin.moved_by(by), self.size)
    }

    /// Whether `point` lies in the rectangle: from its top left corner up to, and not on, its right and bottom
    /// edges.
    #[must_use]
    #[inline]
    pub fn contains(&self, point: Point) -> bool {
        (self.origin.x..self.origin.x + self.size.width).contains(&point.x)
            && (self.origin.y..self.origin.y + self.size.height).contains(&point.y)
    }

    /// Whether `other` lies wholly inside the rectangle, its edges on the rectangle's own included.
    #[must_use]
    pub fn holds(&self, other: Self) -> bool {
        other.origin.x >= self.origin.x
            && other.origin.y >= self.origin.y
            && other.origin.x + other.size.width <= self.origin.x + self.size.width
            && other.origin.y + other.size.height <= self.origin.y + self.size.height
    }

    /// Whether `other` lies inside the rectangle, each of its edges no more than `slack` past the rectangle's.
    #[must_use]
    pub fn holds_within(&self, other: Self, slack: f32) -> bool {
        let grown = Self::new(
            Point::new(self.origin.x - slack, self.origin.y - slack),
            Size::new(
                slack.mul_add(2.0, self.size.width),
                slack.mul_add(2.0, self.size.height),
            ),
        );
        grown.holds(other)
    }

    /// Whether `other` has its top left corner and its size each within `slack` of the rectangle's.
    #[must_use]
    pub fn near(&self, other: Self, slack: f32) -> bool {
        let close = |one: f32, two: f32| (one - two).abs() <= slack;
        close(self.origin.x, other.origin.x)
            && close(self.origin.y, other.origin.y)
            && close(self.size.width, other.size.width)
            && close(self.size.height, other.size.height)
    }

    /// The smallest rectangle that holds both the rectangle and `other`.
    #[must_use]
    pub fn union(&self, other: Self) -> Self {
        let left = self.origin.x.min(other.origin.x);
        let top = self.origin.y.min(other.origin.y);
        let right = (self.origin.x + self.size.width).max(other.origin.x + other.size.width);
        let bottom = (self.origin.y + self.size.height).max(other.origin.y + other.size.height);
        Self::new(Point::new(left, top), Size::new(right - left, bottom - top))
    }

    /// The part of the rectangle that `other` shares, or `None` when they share none or only touch.
    #[must_use]
    pub fn overlap(&self, other: Self) -> Option<Self> {
        let left = self.origin.x.max(other.origin.x);
        let top = self.origin.y.max(other.origin.y);
        let right = (self.origin.x + self.size.width).min(other.origin.x + other.size.width);
        let bottom = (self.origin.y + self.size.height).min(other.origin.y + other.size.height);
        (left < right && top < bottom)
            .then(|| Self::new(Point::new(left, top), Size::new(right - left, bottom - top)))
    }

    /// The point halfway across and halfway down.
    #[must_use]
    pub const fn middle(&self) -> Point {
        Point::new(
            self.origin.x + self.size.width / 2.0,
            self.origin.y + self.size.height / 2.0,
        )
    }

    /// The rectangle scaled, its place too, by a scaling with a factor above 0.
    #[must_use]
    pub fn scaled(self, by: Scaling) -> Self {
        let from_about = |place: f32, about: f32| (place - about).mul_add(by.factor, about);
        Self::new(
            Point::new(
                from_about(self.origin.x, by.about.x),
                from_about(self.origin.y, by.about.y),
            ),
            Size::new(self.size.width * by.factor, self.size.height * by.factor),
        )
    }
}

/// A distance with a direction, such as how far to scroll: `x` to the right and `y` down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector {
    /// The distance to the right.
    pub x: f32,
    /// The distance down.
    pub y: f32,
}

impl Vector {
    /// The vector `x` to the right and `y` down.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// This vector followed by `other`.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    /// The vector of the same length the opposite way.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// How far in from each edge of a rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// How far down from the top edge.
    pub top: f32,
    /// How far left from the right edge.
    pub right: f32,
    /// How far up from the bottom edge.
    pub bottom: f32,
    /// How far right from the left edge.
    pub left: f32,
}

impl Insets {
    /// No distance in from any edge.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// The insets with these distances, clockwise from the top.
    #[must_use]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

/// How many device pixels make one pixel along each axis, such as 1.0, 2.0, 3.0 or 1.25.
///
/// Only a renderer multiplies by it: everything else is in pixels that do not depend on the screen's density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale(pub f32);

/// A uniform scaling about a point, which stays where it is while everything else moves towards it or away from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scaling {
    /// The point that stays where it is.
    pub about: Point,
    /// How many times its size each thing is drawn: below 1 smaller, 1 as it is.
    pub factor: f32,
}

impl Scaling {
    /// A scaling that leaves everything as it is, about the origin.
    pub const NONE: Self = Self::new(Point::new(0.0, 0.0), 1.0);

    /// A scaling about `about` by `factor`.
    #[must_use]
    pub const fn new(about: Point, factor: f32) -> Self {
        Self { about, factor }
    }

    /// Whether it leaves everything as it is.
    #[must_use]
    pub fn is_none(&self) -> bool {
        (self.factor - 1.0).abs() < f32::EPSILON
    }
}

/// A turn about a point, which stays where it is while everything else turns around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// The point that stays where it is.
    pub about: Point,
    /// How far everything turns, in degrees, clockwise on the screen: 0 leaves everything as it is.
    pub degrees: f32,
}

impl Turn {
    /// A turn that leaves everything as it is, about the origin.
    pub const NONE: Self = Self::new(Point::new(0.0, 0.0), 0.0);

    /// A turn about `about` by `degrees`, clockwise on the screen.
    #[must_use]
    pub const fn new(about: Point, degrees: f32) -> Self {
        Self { about, degrees }
    }

    /// Whether it leaves everything as it is.
    #[must_use]
    pub fn is_none(&self) -> bool {
        (self.degrees % 360.0).abs() < f32::EPSILON
    }
}
