use std::cell::RefCell;
use std::rc::Rc;

use reactive_values::Reactive;

struct SharedCell<T>(Rc<RefCell<T>>);

impl<T> Clone for SharedCell<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for SharedCell<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A handle to state an app shares with what it builds in the tree, such as the notebook's shell, which the notebook
/// view's leaf reaches through it.
///
/// It is made with the model's values, in the root's scope, and a set-up passes it in its props, where it compares by
/// the pointer. A value of the graph holds data, not shared state, so the handle is the kit's own.
pub struct LeafSharedState<T: 'static> {
    shared: Reactive<SharedCell<T>>,
}

impl<T> Clone for LeafSharedState<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for LeafSharedState<T> {}

impl<T> std::fmt::Debug for LeafSharedState<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeafSharedState")
            .field("shared", &self.shared)
            .finish()
    }
}

impl<T: 'static> LeafSharedState<T> {
    /// The handle named `name` to `shared`, made in the current scope. Panics outside a set-up.
    #[track_caller]
    #[must_use]
    pub fn new(name: &'static str, shared: Rc<RefCell<T>>) -> Self {
        Self {
            shared: Reactive::new_for_kit(name, SharedCell(shared)),
        }
    }

    /// The shared state, for a leaf to keep.
    #[track_caller]
    #[must_use]
    pub fn get(self) -> Rc<RefCell<T>> {
        self.shared.get_untracked_for_kit().0
    }
}
