use std::rc::Rc;

use host_contract::{HostTime, PointerEvent, ScrollAxis};

use crate::gesture_values::GestureValuesInEffect;
use crate::gestures::recognizer::{
    DoubleTapRecognizer, DragRecognizer, HoldRecognizer, Recognizer, RecognizerAnswer,
    TapRecognizer, Touch, TouchPhase,
};
use crate::gestures::{Gesture, GestureKind, GesturePhase, PairOfGestures};
use crate::view_tree::Sent;

/// A gesture of a view that still takes its touches by the kit's older routing.
pub enum OlderGesture {
    /// A press that the view keeps as the finger lifts over it, and acts on unless it is disabled.
    Press,
    /// The press of a leaf, which keeps the finger it took until it lifts.
    LeafPress,
    /// A rest that opens a menu.
    Hold,
    /// A drag, a row's swipe or the panes' pan, by its name, and whether it takes a move the older routing has not seen
    /// yet.
    Drag(&'static str, Box<dyn Fn(&PointerEvent) -> bool>),
}

/// What the older routing would do with a touch at the moment its contest is asked.
#[derive(Clone, Copy, Debug, Default)]
pub struct OlderRouting {
    /// The view whose press the finger lifts over. It acts on the press unless it is disabled.
    pub press_kept_by: Option<u64>,
    /// Whether a leaf holds the finger.
    pub a_leaf_holds_it: bool,
    /// The view whose menu opens, since the finger has rested on it long enough.
    pub rest_is_over_on: Option<u64>,
}

impl OlderGesture {
    fn answer(
        &self,
        view: u64,
        phase: TouchPhase,
        event: &PointerEvent,
        older: OlderRouting,
    ) -> RecognizerAnswer {
        let lifts = phase == TouchPhase::Lifted;
        let is_mine = match self {
            Self::Press => lifts && older.press_kept_by == Some(view),
            Self::LeafPress => lifts && older.a_leaf_holds_it,
            Self::Hold => older.rest_is_over_on == Some(view),
            Self::Drag(_, takes) => takes(event),
        };
        match (is_mine, lifts) {
            (true, _) => RecognizerAnswer::Mine,
            (false, true) => RecognizerAnswer::NotMine,
            (false, false) => RecognizerAnswer::StillDeciding,
        }
    }

    const fn words(&self) -> &'static str {
        match self {
            Self::Press | Self::LeafPress => "press",
            Self::Hold => "hold",
            Self::Drag(words, _) => words,
        }
    }
}

/// Whose gesture a contestant is.
pub enum ContestantKind<A> {
    /// One a view declares, with what watches the touch for it.
    Declared(Rc<Gesture<A>>, Box<dyn Recognizer>),
    /// The drag of a scroller the kit scrolls itself.
    Scroller(DragRecognizer),
    /// One of a view that still takes its touches by the kit's older routing.
    Older(OlderGesture),
}

/// A recognizer in a contest, with the view it is of.
pub struct Contestant<A> {
    pub view: u64,
    view_name: String,
    pub kind: ContestantKind<A>,
}

impl<A> Contestant<A> {
    pub fn declared(view: u64, view_name: String, gesture: &Rc<Gesture<A>>) -> Self {
        let recognizer: Box<dyn Recognizer> = match &gesture.kind {
            GestureKind::Tap(_) => Box::new(TapRecognizer),
            GestureKind::DoubleTap(_) => Box::new(DoubleTapRecognizer),
            GestureKind::Hold(_) => Box::new(HoldRecognizer),
            GestureKind::Following(following) => (following.recognizer)(),
        };
        Self {
            view,
            view_name,
            kind: ContestantKind::Declared(Rc::clone(gesture), recognizer),
        }
    }

    pub const fn scroller(view: u64, view_name: String, axis: ScrollAxis) -> Self {
        Self {
            view,
            view_name,
            kind: ContestantKind::Scroller(DragRecognizer::along(axis)),
        }
    }

    pub const fn older(view: u64, view_name: String, gesture: OlderGesture) -> Self {
        Self {
            view,
            view_name,
            kind: ContestantKind::Older(gesture),
        }
    }

    pub const fn is_declared(&self) -> bool {
        matches!(self.kind, ContestantKind::Declared(..))
    }

    pub const fn is_scroller(&self) -> bool {
        matches!(self.kind, ContestantKind::Scroller(_))
    }

    /// Whether it is a tap that a view declares.
    pub fn is_a_declared_tap(&self) -> bool {
        matches!(&self.kind, ContestantKind::Declared(gesture, _)
            if matches!(gesture.kind, GestureKind::Tap(_)))
    }

    /// Whether it follows its touch until that lifts.
    pub fn is_following(&self) -> bool {
        matches!(&self.kind, ContestantKind::Declared(gesture, _)
            if matches!(gesture.kind, GestureKind::Following(_)))
    }

    pub fn is_of(&self, gesture: &Rc<Gesture<A>>) -> bool {
        matches!(&self.kind, ContestantKind::Declared(own, _) if Rc::ptr_eq(own, gesture))
    }

    pub fn shares_its_gesture_with(&self, other: &Self) -> bool {
        matches!(&other.kind, ContestantKind::Declared(gesture, _) if self.is_of(gesture))
    }

    /// Its gesture, when that takes two fingers.
    pub fn gesture_of_two_fingers(&self) -> Option<&Rc<Gesture<A>>> {
        match &self.kind {
            ContestantKind::Declared(gesture, recognizer)
                if recognizer.waits_for_a_second_finger() =>
            {
                Some(gesture)
            }
            _ => None,
        }
    }

    /// Whether its view declares that its gesture and `other`'s run together.
    pub fn runs_together_with(&self, other: &Self) -> bool {
        self.view == other.view && self.pair().is_some() && self.pair() == other.pair()
    }

    fn pair(&self) -> Option<PairOfGestures> {
        match &self.kind {
            ContestantKind::Declared(gesture, _) => gesture.pair,
            ContestantKind::Scroller(_) | ContestantKind::Older(_) => None,
        }
    }

    pub fn goes_first(&self) -> bool {
        matches!(&self.kind, ContestantKind::Declared(gesture, _) if gesture.goes_first)
    }

    pub fn asks_again_at(
        &self,
        went_down: HostTime,
        values: &GestureValuesInEffect,
    ) -> Option<HostTime> {
        match &self.kind {
            ContestantKind::Declared(_, recognizer) => recognizer.asks_again_at(went_down, values),
            ContestantKind::Scroller(_) | ContestantKind::Older(_) => None,
        }
    }

    /// What it makes of `touch`, of which `event` is the last the app was told and of which the older routing would make
    /// what `older` says.
    pub fn answer(
        &mut self,
        touch: &Touch,
        event: &PointerEvent,
        older: OlderRouting,
    ) -> RecognizerAnswer {
        match &mut self.kind {
            ContestantKind::Declared(gesture, recognizer) => match recognizer.answer(touch) {
                RecognizerAnswer::Mine
                    if (gesture.only_while.as_ref()).is_some_and(|holds| !holds()) =>
                {
                    RecognizerAnswer::NotMine
                }
                answer => answer,
            },
            ContestantKind::Scroller(recognizer) => recognizer.answer(touch),
            ContestantKind::Older(gesture) => gesture.answer(self.view, touch.phase, event, older),
        }
    }

    /// What its gesture sends of `touch` at the moment `phase`: a tap, a double tap and a hold only as they win.
    pub fn sends(&self, phase: GesturePhase, touch: &Touch) -> Option<Sent<A>>
    where
        A: Clone,
    {
        let ContestantKind::Declared(gesture, _) = &self.kind else {
            return None;
        };
        match &gesture.kind {
            GestureKind::Tap(sent) | GestureKind::DoubleTap(sent) | GestureKind::Hold(sent) => {
                (phase == GesturePhase::Began).then(|| sent.clone())
            }
            GestureKind::Following(following) => Some((following.sends)(phase, touch)),
        }
    }

    /// What a script calls it: its view's name and its own.
    pub fn name(&self) -> String {
        let gesture = match &self.kind {
            ContestantKind::Declared(gesture, _) => gesture.kind.words(),
            ContestantKind::Scroller(_) => "scroll",
            ContestantKind::Older(gesture) => gesture.words(),
        };
        format!("{} {gesture}", self.view_name)
    }
}
