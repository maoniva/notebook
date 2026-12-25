use crate::{Point, Rect, Size};

/// A rectangle by its four edges.
///
/// Two parts cut by the same edges are equal, which the sizes of two [`Rect`]s, each rounded, do not promise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    /// Where it starts across.
    pub left: f32,
    /// Where it starts down.
    pub top: f32,
    /// Where it ends across.
    pub right: f32,
    /// Where it ends down.
    pub bottom: f32,
}

impl Edges {
    /// The part that `other` shares, or `None` when they share none or only touch.
    #[must_use]
    #[inline]
    pub fn overlap(self, other: Self) -> Option<Self> {
        let shared = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (shared.left < shared.right && shared.top < shared.bottom).then_some(shared)
    }

    /// The rectangle with these edges, its size rounded as an `f32` is.
    #[must_use]
    #[inline]
    pub fn rect(self) -> Rect {
        Rect::new(
            Point::new(self.left, self.top),
            Size::new(self.right - self.left, self.bottom - self.top),
        )
    }
}

impl Rect {
    /// The rectangle's edges.
    #[must_use]
    #[inline]
    pub fn edges(&self) -> Edges {
        Edges {
            left: self.origin.x,
            top: self.origin.y,
            right: self.origin.x + self.size.width,
            bottom: self.origin.y + self.size.height,
        }
    }
}
