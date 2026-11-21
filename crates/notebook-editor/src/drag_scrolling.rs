use geometry::{pixels_from_f64, pixels_from_whole, whole_pixels_toward_zero};
use host_contract::HostTime;
use notebook_view::NotebookView;

/// How fast a drag at an edge of the viewport scrolls it: a speed at the edge and a speed for each pixel the pointer
/// is past it, up to a top speed, all in pixels a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragScrollSpeed {
    /// The speed with the pointer just past the edge.
    pub at_the_edge: f64,
    /// The speed added for each pixel the pointer is past the edge.
    pub per_pixel: f64,
    /// The fastest it scrolls.
    pub top: f64,
}

impl DragScrollSpeed {
    /// The speed with the pointer `distance_past` pixels past the edge.
    #[must_use]
    pub fn at(self, distance_past: f32) -> f64 {
        f64::from(distance_past.abs())
            .mul_add(self.per_pixel, self.at_the_edge)
            .min(self.top)
    }
}

/// How fast dragging a selection past the viewport scrolls: `NSTextView`'s speed.
///
/// `NSTextView` moves its view every tenth of a second by 6 points more than the pointer is past the edge, with no top
/// speed (`docs/research/edge-scrolling.md`).
pub const SELECTION_DRAG_SCROLL_SPEED: DragScrollSpeed = DragScrollSpeed {
    at_the_edge: 60.0,
    per_pixel: 10.0,
    top: f64::INFINITY,
};

/// How fast dragging a list item into the band at an edge of the viewport scrolls, for each pixel it is into the band.
pub const LIST_DRAG_SCROLL_SPEED: DragScrollSpeed = DragScrollSpeed {
    at_the_edge: 0.0,
    per_pixel: 20.0,
    top: 6000.0,
};

/// The scrolling while a selection or a list item is dragged past the top or bottom of the viewport.
///
/// The viewport moves toward the pointer at its [`DragScrollSpeed`] for how far the pointer is past the edge, timed
/// on the host's clock from the moment the pointer went past, in whole pixels with the fractions carried on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragScrolling {
    speed: DragScrollSpeed,
    since: Option<HostTime>,
    fraction: f32,
}

impl DragScrolling {
    /// Scrolling at `speed` that has not started.
    #[must_use]
    pub const fn new(speed: DragScrollSpeed) -> Self {
        Self {
            speed,
            since: None,
            fraction: 0.0,
        }
    }

    /// Moves the viewport of `view` for the time from the last call to `now`, with the pointer `distance_past` the
    /// viewport: in pixels, below it when positive, above it when negative, and inside it when zero, which stops
    /// the scrolling.
    pub fn follow(&mut self, view: &mut NotebookView, distance_past: f32, now: HostTime) {
        if !Self::goes_on(view, distance_past) {
            *self = Self::new(self.speed);
            return;
        }
        let Some(since) = self.since.replace(now) else {
            return;
        };
        let seconds = now.0.saturating_sub(since.0).as_secs_f64();
        let speed = self.speed.at(distance_past);
        let distance = pixels_from_f64(speed * seconds) + self.fraction;
        let whole = whole_pixels_toward_zero(distance);
        self.fraction = distance - pixels_from_whole(whole);
        let pixels = i64::from(whole) * if distance_past < 0.0 { -1 } else { 1 };
        view.scroll_by(pixels);
    }

    /// Whether the scrolling goes on with the pointer `distance_past` the viewport of `view`, so that another frame
    /// is wanted: while the pointer is past an edge, and the viewport has not reached that end of the notebook view.
    #[must_use]
    pub fn goes_on(view: &NotebookView, distance_past: f32) -> bool {
        if distance_past < 0.0 {
            view.viewport_offset() > 0
        } else if distance_past > 0.0 {
            view.viewport_bottom() < view.notebook_height()
        } else {
            false
        }
    }
}
