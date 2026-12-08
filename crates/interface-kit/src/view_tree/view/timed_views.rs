use crate::view_tree::view::View;

/// How a view's visits in the passes of the layout and in drawing are timed, with part timing on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitTiming {
    /// As a step, timed only inside a view timed as a part.
    Step,
    /// As a part named after the view, inside the pass, with each view inside it as a step.
    PartWithSteps,
}

impl<A> View<A> {
    /// The view with its visits timed as a part named after it, in each pass of the layout and in drawing, and the
    /// visit of each view inside it as a step, so that with part timing on a frame shows which views each pass
    /// visits there and what they cost; with it off, nothing is timed. The frame log writes each view's name in a
    /// place, so neither its name nor those of the views inside it may hold `/` or `=`.
    #[must_use]
    pub const fn timed(mut self) -> Self {
        self.visit_timing = VisitTiming::PartWithSteps;
        self
    }
}
