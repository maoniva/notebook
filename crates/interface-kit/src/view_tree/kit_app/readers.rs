use super::KitApp;

impl<M, V, A> KitApp<M, V, A> {
    /// The views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        &self.drawn_again
    }

    /// The model's values, as its parts made them in the root's scope.
    #[must_use]
    pub const fn values(&self) -> &V {
        &self.values
    }
}
