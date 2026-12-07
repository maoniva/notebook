use std::rc::Rc;

use host_contract::KeyEvent;

use crate::describing::ControlDescription;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

impl<A: 'static> View<A> {
    /// The view sending the action a plain function gives of a key that reaches it: a key sent to it while it has the
    /// keyboard's focus, or one that the focused view inside it and the views between did not take.
    #[must_use]
    pub fn on_key(mut self, on_key: fn(&KeyEvent) -> Option<A>) -> Self {
        self.on_key = Some(Rc::new(move |key| on_key(key).map(Sent::Action)));
        self
    }

    /// The view sending `action` for each key that `keys` names that reaches it, as [`View::on_key`] does, before a
    /// press by Return or Space, such as a menu button's keys that open its menu. A view has one function for its keys:
    /// this one takes the place of an `on_key` set before, and a later `on_key` takes its place.
    #[must_use]
    pub fn on_keys(mut self, keys: fn(&KeyEvent) -> bool, action: A) -> Self
    where
        A: Clone + 'static,
    {
        self.on_key = Some(Rc::new(move |key| {
            keys(key).then(|| Sent::Action(action.clone()))
        }));
        self
    }

    /// The view sending the action a plain function gives of a key sent to one of the controls it describes from a
    /// property while that control has the keyboard's focus, given the control's description, for a view that
    /// describes several controls.
    #[must_use]
    pub fn on_described_key(
        mut self,
        on_key: fn(&ControlDescription, &KeyEvent) -> Option<A>,
    ) -> Self {
        self.on_described_key = Some(Rc::new(move |described, key| {
            on_key(described, key).map(Sent::Action)
        }));
        self
    }
}
