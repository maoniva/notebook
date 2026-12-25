use std::ops::Range;

/// The stretch of a long content that is drawn, along the axis it scrolls and in the content's own coordinates: what
/// its viewport shows and one viewport's length past each end of it, kept as it is until the viewport comes within
/// half its length of an end of the stretch that is not past the content's own.
///
/// Both ends lie on whole pixels, so that a layer that covers the stretch covers whole device pixels at a whole scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnStretch {
    start: f64,
    end: f64,
}

impl DrawnStretch {
    fn around(viewport: &Range<f64>) -> Self {
        let length = viewport.end - viewport.start;
        Self {
            start: (viewport.start - length).floor(),
            end: (viewport.end + length).ceil(),
        }
    }

    /// The stretch to draw while `viewport` of a content `content_length` long shows, where `last` was drawn before.
    pub fn after(last: Option<Self>, viewport: &Range<f64>, content_length: f64) -> Self {
        last.filter(|last| last.reaches_past(viewport, content_length))
            .unwrap_or_else(|| Self::around(viewport))
    }

    fn reaches_past(&self, viewport: &Range<f64>, content_length: f64) -> bool {
        let half_a_viewport = (viewport.end - viewport.start) / 2.0;
        let holds_the_start = self.start <= 0.0;
        let holds_the_end = self.end >= content_length;
        (holds_the_start || viewport.start - self.start >= half_a_viewport)
            && (holds_the_end || self.end - viewport.end >= half_a_viewport)
    }

    /// Where the stretch starts and ends.
    pub const fn ends(self) -> Range<f64> {
        self.start..self.end
    }
}
