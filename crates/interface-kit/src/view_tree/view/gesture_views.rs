use crate::gestures::{DeclaredGestures, Gesture};
use crate::view_tree::view::View;

impl<A> View<A> {
    /// The view taking `gesture`, beside those it declared before. Which gesture of this view, of the views around it
    /// and of the scrollers there wins a touch is settled as `docs/design/gestures.md` says, "The contest". A mouse's
    /// press goes to the gestures of the innermost view that takes it alone.
    #[must_use]
    pub fn gesture(mut self, gesture: Gesture<A>) -> Self {
        self.gestures
            .get_or_insert_with(|| Box::new(DeclaredGestures(Vec::new())))
            .0
            .push(gesture);
        self
    }
}
