use geometry::{pixels_from_f64, pixels_from_whole, whole_pixels_toward_zero};
use host_contract::HostTime;
use notebook_view::NotebookView;

/// How fast dragging past the viewport scrolls, in pixels a second for each pixel the pointer is past its edge.
pub const DRAG_SCROLL_SPEED_PER_PIXEL: f64 = 20.0;

/// The fastest dragging past the viewport scrolls, in pixels a second.
pub const DRAG_SCROLL_TOP_SPEED: f64 = 6000.0;

/// The scrolling while a selection is dragged past the top or bottom of the viewport.
///
/// The viewport moves toward the pointer at [`DRAG_SCROLL_SPEED_PER_PIXEL`] for each pixel the pointer is past the
/// edge, up to [`DRAG_SCROLL_TOP_SPEED`], timed on the host's clock from the moment the pointer went past, in whole
/// pixels with the fractions carried on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragScrolling {
    since: Option<HostTime>,
    fraction: f32,
}

impl DragScrolling {
    /// Moves the viewport of `view` for the time from the last call to `now`, with the pointer `distance_past` the
    /// viewport: in pixels, below it when positive, above it when negative, and inside it when zero, which stops
    /// the scrolling.
    pub fn follow(&mut self, view: &mut NotebookView, distance_past: f32, now: HostTime) {
        if !Self::goes_on(view, distance_past) {
            *self = Self::default();
            return;
        }
        let Some(since) = self.since.replace(now) else {
            return;
        };
        let seconds = now.0.saturating_sub(since.0).as_secs_f64();
        let speed = (f64::from(distance_past.abs()) * DRAG_SCROLL_SPEED_PER_PIXEL)
            .min(DRAG_SCROLL_TOP_SPEED);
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
