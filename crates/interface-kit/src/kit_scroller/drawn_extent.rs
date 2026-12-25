use std::ops::Range;

/// The part of a long content that is drawn, along the axis it scrolls and in coordinates that stay with the content.
///
/// It is what the content's viewport shows and one viewport's length past each end of it, kept as it is until the
/// viewport comes within half its length of an end of the extent that is not past the content's own. Both ends lie on
/// whole pixels, so that a layer that covers the extent covers whole device pixels at a whole scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnExtent {
    start: f64,
    end: f64,
}

impl DrawnExtent {
    fn around(viewport: &Range<f64>) -> Self {
        let length = viewport.end - viewport.start;
        Self {
            start: (viewport.start - length).floor(),
            end: (viewport.end + length).ceil(),
        }
    }

    /// The extent to draw while `viewport` of the content that lies in `content` shows, where `last` was drawn before.
    #[must_use]
    pub fn after(last: Option<Self>, viewport: &Range<f64>, content: &Range<f64>) -> Self {
        last.filter(|last| last.reaches_past(viewport, content))
            .unwrap_or_else(|| Self::around(viewport))
    }

    fn reaches_past(&self, viewport: &Range<f64>, content: &Range<f64>) -> bool {
        let half_a_viewport = (viewport.end - viewport.start) / 2.0;
        let holds_the_start = self.start <= content.start;
        let holds_the_end = self.end >= content.end;
        (holds_the_start || viewport.start - self.start >= half_a_viewport)
            && (holds_the_end || self.end - viewport.end >= half_a_viewport)
    }

    /// Where the extent starts and ends.
    #[must_use]
    pub const fn ends(self) -> Range<f64> {
        self.start..self.end
    }
}
