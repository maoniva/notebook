use std::fmt::Debug;
use std::rc::Rc;

use reactive_values::{Reactive, ValueData};

use crate::view_tree::sent::{ActionRecord, Sent, SentMap};
use crate::view_tree::view::View;

/// What a store is made from: its model, and the plain functions around it, as the kit's app is given for the
/// interface model (`docs/design/components.md`, "Stores").
#[derive(Debug)]
pub struct StoreParts<M, V, B, U> {
    /// The model the store starts with.
    pub model: M,
    /// Makes the model's reactive values, in the scope the store is made in.
    pub make_values: fn(&M) -> V,
    /// Writes the model into its reactive values after each of its actions, each value stamped only if it changed.
    pub stamp_values: fn(&M, &V),
    /// Applies one of its actions to the model, giving back the new model and the action, if any, it sends up to the
    /// parent of the view that holds it.
    pub apply: fn(M, B) -> (M, Option<U>),
}

/// A handle to a store: a small model beside the screen that owns it, with an action type of its own.
///
/// The views inside [`View::sending_to`] send it actions of type `B`, and it sends actions of its parent's type `U`
/// up. It is `Copy`, not `Send`, and lives in the scope it was made in, so it goes with its component.
pub struct Store<M, V, B, U> {
    name: &'static str,
    model: Reactive<M>,
    values: V,
    stamp_values: fn(&M, &V),
    apply: fn(M, B) -> (M, Option<U>),
}

impl<M, V: Copy, B, U> Clone for Store<M, V, B, U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M, V: Copy, B, U> Copy for Store<M, V, B, U> {}

impl<M, V, B, U> Debug for Store<M, V, B, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Makes the store named `name` from `parts` in the current scope, with its model's reactive values. Panics outside a
/// set-up, naming it and the line, as any value made there does.
#[track_caller]
#[must_use]
pub fn store<M, V, B, U>(name: &'static str, parts: StoreParts<M, V, B, U>) -> Store<M, V, B, U>
where
    M: Clone + PartialEq + ValueData + 'static,
    V: Copy + 'static,
    B: Clone + ValueData + Debug + 'static,
    U: 'static,
{
    let StoreParts {
        model,
        make_values,
        stamp_values,
        apply,
    } = parts;
    let held = Reactive::new(name, model.clone());
    Store {
        name,
        model: held,
        values: make_values(&model),
        stamp_values,
        apply,
    }
}

impl<M, V, B, U> Store<M, V, B, U>
where
    M: Clone + PartialEq + ValueData + 'static,
    V: Copy + 'static,
    B: Clone + ValueData + Debug + 'static,
    U: 'static,
{
    /// The reactive values of its model's fields, which its component and their children read through their props.
    #[must_use]
    pub const fn values(self) -> V {
        self.values
    }

    fn apply_action(self, action: B, record: &mut ActionRecord) -> Option<U> {
        if !self.model.is_live() {
            return None;
        }
        if let Some(record) = record {
            record.push(format!("{}: {action:?}", self.name));
        }
        let model = self.model.get_untracked_for_kit();
        let (model, upward) = (self.apply)(model, action);
        (self.stamp_values)(&model, &self.values);
        self.model.set(model);
        upward
    }
}

impl<B: Clone + ValueData + Debug + 'static> View<B> {
    /// The view, whose actions of type `B`, sent by any view inside it, go to `store`; what the store's function sends
    /// up goes on to the parent, of type `U`, in the same event, after the store's own action.
    #[must_use]
    pub fn sending_to<M, V, U>(self, store: Store<M, V, B, U>) -> View<U>
    where
        M: Clone + PartialEq + ValueData + 'static,
        V: Copy + 'static,
        U: 'static,
    {
        self.across(&SentMap::new(move |action: B| {
            Sent::ToStore(Rc::new(move |record| {
                store.apply_action(action.clone(), record).map(Sent::Action)
            }))
        }))
    }
}
