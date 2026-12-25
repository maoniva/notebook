use super::KitApp;
use crate::view_tree::layer::LayersOff;

impl<M, V, A> KitApp<M, V, A> {
    /// The same app with the kinds of layer `layers_off` off, asked for before a host starts it.
    ///
    /// A frame shows the same either way, except that a view inside an off layer may lie a device pixel away while the
    /// layer is moved by part of a device pixel, so this is for a test and a measurement to compare the two.
    #[must_use]
    pub fn with_layers_off(self, layers_off: LayersOff) -> Self {
        Self { layers_off, ..self }
    }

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
