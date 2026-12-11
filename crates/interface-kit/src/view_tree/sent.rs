use std::rc::Rc;

/// The record of the actions applied since the last frame, each named by the store it went to or `app`, while the kit's
/// app keeps one.
pub type ActionRecord = Option<Vec<String>>;

/// Applies an action to its store, recording it, and gives what the store sends up.
pub type StoreApply<A> = Rc<dyn Fn(&mut ActionRecord) -> Option<Sent<A>>>;

/// What a view sends: an action of its tree's type, or one for a store between the view and the root, which the kit
/// applies to the store before whatever the store sends up.
pub enum Sent<A> {
    /// An action of the tree's type, for the app or the boundary above.
    Action(A),
    /// An action for a store, applied when the kit's app applies what an event sent; it gives what the store sends up.
    ToStore(StoreApply<A>),
}

impl<A: Clone> Clone for Sent<A> {
    fn clone(&self) -> Self {
        match self {
            Self::Action(action) => Self::Action(action.clone()),
            Self::ToStore(apply) => Self::ToStore(Rc::clone(apply)),
        }
    }
}

impl<A> std::fmt::Debug for Sent<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Action(_) => f.write_str("Sent::Action"),
            Self::ToStore(_) => f.write_str("Sent::ToStore"),
        }
    }
}

impl<A> Sent<A> {
    /// Applies the actions of stores that this leads through, in order up to the root, recording each, and gives the
    /// app's action at the end, if the last store sent one.
    pub fn into_action(self, record: &mut ActionRecord) -> Option<A> {
        let mut sent = self;
        loop {
            match sent {
                Self::Action(action) => return Some(action),
                Self::ToStore(apply) => sent = apply(record)?,
            }
        }
    }
}

/// How the actions of a view of type `B` reach its parent's type `A` at a boundary: a plain mapping, or a store.
pub struct SentMap<B, A>(Rc<dyn Fn(B) -> Sent<A>>);

impl<B, A> Clone for SentMap<B, A> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<B: 'static, A: 'static> SentMap<B, A> {
    pub fn new(map: impl Fn(B) -> Sent<A> + 'static) -> Self {
        Self(Rc::new(map))
    }

    /// What `sent` becomes above the boundary: an action mapped, or a store's action whose upward action is mapped.
    pub fn sent(&self, sent: Sent<B>) -> Sent<A> {
        match sent {
            Sent::Action(action) => (self.0)(action),
            Sent::ToStore(apply) => {
                let map = self.clone();
                Sent::ToStore(Rc::new(move |record| {
                    apply(record).map(|upward| map.sent(upward))
                }))
            }
        }
    }
}
