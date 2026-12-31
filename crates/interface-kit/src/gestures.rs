use std::rc::Rc;

use geometry::Point;

use crate::view_tree::{Property, Sent, SentMap};

mod contest;
mod contestant;
mod recognizer;

pub use contest::{Asked, Contest, LastTap, TouchMoment, TouchOutcome};
pub use contestant::{Contestant, OlderGesture, OlderRouting};
pub use recognizer::{DragDirection, TouchPhase};

/// What the finger or the mouse that won a drag did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// The drag won its touch: it has gone the drag distance.
    Began,
    /// It moved on.
    Moved,
    /// It let go.
    Ended,
    /// The platform took the touch away.
    Cancelled,
}

/// One moment of a drag that won its touch, as its action is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureDrag {
    /// What it did.
    pub phase: DragPhase,
    /// Where the touch went down, in the app area.
    pub went_down_at: Point,
    /// Where it is now, in the app area.
    pub position: Point,
}

/// A gesture a view takes, declared with [`View::gesture`](crate::View::gesture), and what it sends when it wins its
/// touch.
///
/// A touch is a contest between the gestures of the topmost view it goes down on, those of the views around it and the
/// scrollers there (`docs/design/gestures.md`, "The contest"). One wins and keeps the touch until it lifts or the
/// platform takes it.
pub struct Gesture<A> {
    pub(crate) kind: GestureKind<A>,
    pub(crate) goes_first: bool,
    pub(crate) only_while: Option<Rc<dyn Fn() -> bool>>,
}

/// The gestures a view declares, in order, which a view that declares some keeps beside itself, since most declare none.
pub struct DeclaredGestures<A>(pub Vec<Gesture<A>>);

impl<A> DeclaredGestures<A> {
    /// The gestures, each to be shared with the contests it takes part in.
    pub fn shared(self) -> SharedGestures<A> {
        SharedGestures(self.0.into_iter().map(Rc::new).collect())
    }
}

/// The gestures a mounted view declares, in order.
pub struct SharedGestures<A>(pub Vec<Rc<Gesture<A>>>);

impl<B: 'static> DeclaredGestures<B> {
    /// The gestures, what they send mapped into `A` at a boundary.
    pub fn across<A: 'static>(self, map: &SentMap<B, A>) -> DeclaredGestures<A> {
        DeclaredGestures(
            (self.0.into_iter())
                .map(|gesture| gesture.across(map))
                .collect(),
        )
    }
}

/// Which gesture it is, with what it sends.
pub enum GestureKind<A> {
    Tap(Sent<A>),
    DoubleTap(Sent<A>),
    Hold(Sent<A>),
    Drag {
        directions: &'static [DragDirection],
        sends: Rc<dyn Fn(GestureDrag) -> Sent<A>>,
    },
}

impl<A> std::fmt::Debug for Gesture<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gesture")
            .field("kind", &self.kind.words())
            .field("goes_first", &self.goes_first)
            .finish_non_exhaustive()
    }
}

impl<A> GestureKind<A> {
    /// What a script calls it, after its view's name.
    pub const fn words(&self) -> &'static str {
        match self {
            Self::Tap(_) => "tap",
            Self::DoubleTap(_) => "double tap",
            Self::Hold(_) => "hold",
            Self::Drag { .. } => "drag",
        }
    }
}

impl<A> Gesture<A> {
    pub(crate) const fn is_double_tap(&self) -> bool {
        matches!(self.kind, GestureKind::DoubleTap(_))
    }

    const fn new(kind: GestureKind<A>) -> Self {
        Self {
            kind,
            goes_first: false,
            only_while: None,
        }
    }

    /// The finger lifts near where it went down, before a hold's time has passed. It never waits to see whether a
    /// second tap follows.
    #[must_use]
    pub const fn tap(action: A) -> Self {
        Self::new(GestureKind::Tap(Sent::Action(action)))
    }

    /// A second tap follows a tap on the same view, near it and soon after. Both taps count for a view that takes
    /// single taps too: the first sends the tap's action, and the second only this one. Under a mouse it wins as the
    /// second press goes down.
    #[must_use]
    pub const fn double_tap(action: A) -> Self {
        Self::new(GestureKind::DoubleTap(Sent::Action(action)))
    }

    /// The finger rests for the hold's time. A mouse holds nothing.
    #[must_use]
    pub const fn hold(action: A) -> Self {
        Self::new(GestureKind::Hold(Sent::Action(action)))
    }

    /// The finger or the mouse goes the drag distance in one of `directions`, by the way it went farthest. It sends
    /// the action `sends` gives of each moment from there on.
    #[must_use]
    pub fn drag(directions: &'static [DragDirection], sends: fn(GestureDrag) -> A) -> Self
    where
        A: 'static,
    {
        Self::new(GestureKind::Drag {
            directions,
            sends: Rc::new(move |drag| Sent::Action(sends(drag))),
        })
    }

    /// The gesture winning only while a property's value is true, such as that content is at its top. It is read as
    /// the gesture would win, and one that may not then is out of the contest.
    #[must_use]
    pub fn only_while(mut self, condition: impl Property<bool>) -> Self {
        self.only_while = Some(Rc::new(move || condition.read_with(|holds| *holds)));
        self
    }

    /// The gesture winning over every other that would win at the same moment, wherever its view lies, for the
    /// `reason` given. It is the exception to the innermost view's winning.
    ///
    /// # Panics
    ///
    /// On an empty reason.
    #[must_use]
    pub const fn goes_first(mut self, reason: &'static str) -> Self {
        assert!(
            !reason.is_empty(),
            "a gesture that goes first says why it does"
        );
        self.goes_first = true;
        self
    }
}

impl<B: 'static> Gesture<B> {
    pub(crate) fn across<A: 'static>(self, map: &SentMap<B, A>) -> Gesture<A> {
        let kind = match self.kind {
            GestureKind::Tap(sent) => GestureKind::Tap(map.sent(sent)),
            GestureKind::DoubleTap(sent) => GestureKind::DoubleTap(map.sent(sent)),
            GestureKind::Hold(sent) => GestureKind::Hold(map.sent(sent)),
            GestureKind::Drag { directions, sends } => {
                let map = map.clone();
                GestureKind::Drag {
                    directions,
                    sends: Rc::new(move |drag| map.sent(sends(drag))),
                }
            }
        };
        Gesture {
            kind,
            goes_first: self.goes_first,
            only_while: self.only_while,
        }
    }
}
