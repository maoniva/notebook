use std::rc::Rc;

use host_contract::KeyEvent;

use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

impl<A: 'static> View<A> {
    /// The view sending the action a plain function gives of a key that reaches it: a key sent to it while it has the
    /// keyboard's focus, or one that the focused view inside it and the views between did not take.
    #[must_use]
    pub fn on_key(self, on_key: fn(&KeyEvent) -> Option<A>) -> Self {
        self.on_key_for_kit(on_key)
    }

    /// The view sending the action a function that may read other values gives of a key that reaches it, as
    /// [`View::on_key`] does: for the kit's own views alone, such as a choice that reads what is chosen.
    #[must_use]
    pub fn on_key_for_kit(mut self, on_key: impl Fn(&KeyEvent) -> Option<A> + 'static) -> Self {
        self.on_key = Some(Rc::new(move |key| on_key(key).map(Sent::Action)));
        self
    }

    /// The view sending `action` for each key that `keys` names that reaches it, as [`View::on_key`] does, before a
    /// press by Return or Space, such as a menu button's keys that open its menu. A view has one function for its keys:
    /// this one takes the place of an `on_key` set before, and a later `on_key` takes its place.
    #[must_use]
    pub fn on_keys(mut self, keys: fn(&KeyEvent) -> bool, action: A) -> Self
    where
        A: Clone,
    {
        self.on_key = Some(Rc::new(move |key| {
            keys(key).then(|| Sent::Action(action.clone()))
        }));
        self
    }

    #[must_use]
    pub(crate) fn on_keys_sent(mut self, keys: fn(&KeyEvent) -> bool, sent: Sent<A>) -> Self
    where
        A: Clone,
    {
        self.on_key = Some(Rc::new(move |key| keys(key).then(|| sent.clone())));
        self
    }
}
