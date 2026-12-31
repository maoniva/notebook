use crate::gestures::{DeclaredGestures, Gesture, PairOfGestures};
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

    /// The view taking `one` and `other`, which run together for the `reason` given: when one wins a touch the other goes
    /// on deciding and may win it too, as a pinch and a drag do. It is the exception to one gesture's winning.
    ///
    /// # Panics
    ///
    /// On an empty reason.
    #[must_use]
    pub fn gestures_together(
        self,
        mut one: Gesture<A>,
        mut other: Gesture<A>,
        reason: &'static str,
    ) -> Self {
        assert!(
            !reason.is_empty(),
            "gestures that run together say why they do"
        );
        let declared = self
            .gestures
            .as_ref()
            .map_or(0, |gestures| gestures.0.len());
        one.pair = Some(PairOfGestures(declared));
        other.pair = one.pair;
        self.gesture(one).gesture(other)
    }
}
