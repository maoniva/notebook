//! Points, sizes and rectangles, in pixels that do not depend on the screen's density.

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
}
