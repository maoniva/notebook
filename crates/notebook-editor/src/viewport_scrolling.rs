use geometry::{pixels_from_whole, whole_pixels_toward_zero};
use host_contract::ScrollDelta;
use notebook_view::NotebookView;

/// How many text lines one line of a wheel that clicks moves the viewport.
pub const SCROLL_LINE_IN_TEXT_LINES: u16 = 3;

/// What scrolling input means for a notebook view: how far each scroll moves its viewport.
///
/// A line from a wheel that clicks is [`SCROLL_LINE_IN_TEXT_LINES`] text lines. The viewport moves in whole pixels,
/// and the fraction of a pixel left over is carried to the next scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewportScrolling {
    pixels_carried: f32,
}

impl ViewportScrolling {
    /// Moves the viewport of `view` by `delta`, in a text layout environment whose lines are `line_height` pixels
    /// tall, and stops at either end. Returns whether the viewport offset changed.
    pub fn scroll(
        &mut self,
        view: &mut NotebookView,
        delta: ScrollDelta,
        line_height: u16,
    ) -> bool {
        let pixels = match delta {
            ScrollDelta::Lines(lines) => {
                lines.y * f32::from(line_height) * f32::from(SCROLL_LINE_IN_TEXT_LINES)
            }
            ScrollDelta::Pixels(pixels) => pixels.y,
        };
        self.pixels_carried += pixels;
        let whole_pixels = whole_pixels_toward_zero(self.pixels_carried);
        self.pixels_carried -= pixels_from_whole(whole_pixels);
        let viewport_offset_before = view.viewport_offset();
        view.scroll_by(i64::from(whole_pixels));
        view.viewport_offset() != viewport_offset_before
    }
}
