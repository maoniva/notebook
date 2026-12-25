use super::KitApp;

impl<M, V, A> KitApp<M, V, A> {
    /// The views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        &self.drawn_again
    }

    /// The name of the view that declares the layer of `key`, as a script gives it, or `None` when no view in the tree
    /// or in a mounted overlay has it.
    ///
    /// A layer group carries only its key, so the script runner's layer checks name the one at fault through this.
    #[must_use]
    pub fn name_of_layer(&self, key: u64) -> Option<String>
    where
        A: Clone + 'static,
    {
        self.tree.name_of_layer(key)
    }

    /// The model's values, as its parts made them in the root's scope.
    #[must_use]
    pub const fn values(&self) -> &V {
        &self.values
    }
}
