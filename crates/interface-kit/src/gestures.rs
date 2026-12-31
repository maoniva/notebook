use std::rc::Rc;

use geometry::Point;

use crate::gestures::recognizer::{
    DragRecognizer, EverythingRecognizer, HoldRecognizer, PinchRecognizer,
};

use crate::view_tree::{Property, Sent, SentMap};

mod contest;
mod contestant;
mod recognizer;
mod two_fingers;

pub use contest::{Asked, Contest, LastTap, TouchMoment, TouchOutcome};
pub use contestant::{Contestant, OlderGesture, OlderRouting};
pub use recognizer::{
    DragDirection, Recognizer, RecognizerAnswer, SecondFinger, Touch, TouchPhase,
};

pub use two_fingers::{
    end_contest_of, hear_of_finger_beside, pair_the_last, place_of_contest_beside,
};

/// What the finger, the two fingers or the mouse that a gesture won did, for a gesture that follows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    /// The gesture won its touch.
    Began,
    /// A finger moved on.
    Moved,
    /// It let go, or either finger of two did.
    Ended,
    /// The platform took the touch away.
    Cancelled,
}

/// One moment of a gesture that won its touch and follows it, such as a drag, as its action is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureDrag {
    /// What it did.
    pub phase: GesturePhase,
    /// Where the touch went down, in the app area.
    pub went_down_at: Point,
    /// Where it is now, in the app area.
    pub position: Point,
}

impl GestureDrag {
    const fn of(phase: GesturePhase, touch: &Touch) -> Self {
        Self {
            phase,
            went_down_at: touch.went_down.point,
            position: touch.now.point,
        }
    }
}

/// One moment of a pinch that won its two fingers, as its action is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GesturePinch {
    /// What the fingers did.
    pub phase: GesturePhase,
    /// How many times as far apart they are as when the second went down.
    pub scale: f32,
    /// The point halfway between them, in the app area.
    pub centre: Point,
}

const CLOSEST_FINGERS: f32 = 1.0;

impl GesturePinch {
    fn of(phase: GesturePhase, touch: &Touch) -> Self {
        let own = touch.now.point;
        touch.second_finger.map_or(
            Self {
                phase,
                scale: 1.0,
                centre: own,
            },
            |other| Self {
                phase,
                scale: own.distance_to(other.now_at)
                    / (other.own_was_at.distance_to(other.was_at)).max(CLOSEST_FINGERS),
                centre: Point::new(
                    f32::midpoint(own.x, other.now_at.x),
                    f32::midpoint(own.y, other.now_at.y),
                ),
            },
        )
    }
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
    pub(crate) pair: Option<PairOfGestures>,
}

/// Which two gestures of a view run together: the place of the first among those the view declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairOfGestures(pub usize);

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
    /// One that follows its touch until that lifts, such as a drag, or one a view brought a recognizer for.
    Following(FollowingGesture<A>),
}

type MakeRecognizer = Rc<dyn Fn() -> Box<dyn Recognizer>>;

type SendsOfTouch<A> = Rc<dyn Fn(GesturePhase, &Touch) -> Sent<A>>;

/// A gesture that sends an action for each moment of its touch from when it wins it, by what a script calls it.
pub struct FollowingGesture<A> {
    pub words: &'static str,
    pub recognizer: MakeRecognizer,
    pub sends: SendsOfTouch<A>,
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
            Self::Following(following) => following.words,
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
            pair: None,
        }
    }

    fn following<R: Recognizer + 'static>(
        words: &'static str,
        recognizer: impl Fn() -> R + 'static,
        sends: impl Fn(GesturePhase, &Touch) -> A + 'static,
    ) -> Self {
        Self::new(GestureKind::Following(FollowingGesture {
            words,
            recognizer: Rc::new(move || Box::new(recognizer())),
            sends: Rc::new(move |phase, touch| Sent::Action(sends(phase, touch))),
        }))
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
        Self::following(
            "drag",
            move || DragRecognizer { directions },
            move |phase, touch| sends(GestureDrag::of(phase, touch)),
        )
    }

    /// The finger rests for the hold's time, and has the gesture from then on, whichever way it goes. It sends the
    /// action `sends` gives of each moment from there on, the first as the rest is over. A mouse holds nothing.
    #[must_use]
    pub fn hold_then_drag(sends: fn(GestureDrag) -> A) -> Self
    where
        A: 'static,
    {
        Self::following(
            "hold then drag",
            || HoldRecognizer,
            move |phase, touch| sends(GestureDrag::of(phase, touch)),
        )
    }

    /// Whatever the finger or the mouse does from when it goes down, before any other gesture can win. It sends the
    /// action `sends` gives of each moment.
    #[must_use]
    pub fn everything(sends: fn(GestureDrag) -> A) -> Self
    where
        A: 'static,
    {
        Self::following(
            "everything",
            || EverythingRecognizer,
            move |phase, touch| sends(GestureDrag::of(phase, touch)),
        )
    }

    /// Two fingers go the drag distance apart or together. It sends the action `sends` gives of each moment from there
    /// on, until either lifts.
    #[must_use]
    pub fn pinch(sends: fn(GesturePinch) -> A) -> Self
    where
        A: 'static,
    {
        Self::following(
            "pinch",
            || PinchRecognizer,
            move |phase, touch| sends(GesturePinch::of(phase, touch)),
        )
    }

    /// The gesture that a recognizer of the view's own knows, which `recognizer` makes anew for each touch and a script
    /// calls `words`. It sends the action `sends` gives of the touch as the recognizer claims it, at each move from there
    /// on and as it ends.
    #[must_use]
    pub fn recognized_by<R: Recognizer + 'static>(
        words: &'static str,
        recognizer: fn() -> R,
        sends: fn(GesturePhase, &Touch) -> A,
    ) -> Self
    where
        A: 'static,
    {
        Self::following(words, recognizer, sends)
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
            GestureKind::Following(FollowingGesture {
                words,
                recognizer,
                sends,
            }) => {
                let map = map.clone();
                GestureKind::Following(FollowingGesture {
                    words,
                    recognizer,
                    sends: Rc::new(move |phase, touch| map.sent(sends(phase, touch))),
                })
            }
        };
        Gesture {
            kind,
            goes_first: self.goes_first,
            only_while: self.only_while,
            pair: self.pair,
        }
    }
}
