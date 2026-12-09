use super::KitApp;

impl<M, V, A> KitApp<M, V, A> {
    /// The model's values, as made when the root was set up.
    #[must_use]
    pub const fn values(&self) -> &V {
        &self.values
    }

    /// The views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        &self.drawn_again
    }
}
