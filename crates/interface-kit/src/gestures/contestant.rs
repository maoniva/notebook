use std::rc::Rc;

use host_contract::{HostTime, PointerEvent, ScrollAxis};

use crate::gesture_values::GestureValuesInEffect;
use crate::gestures::recognizer::{
    DoubleTapRecognizer, DragRecognizer, HoldRecognizer, Recognizer, RecognizerAnswer,
    TapRecognizer, Touch, TouchPhase,
};
use crate::gestures::{Gesture, GestureKind};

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

/// What the older routing would do at the moment a contest is asked of: the view whose press would keep a finger that
/// lifted, which acts on it unless it is disabled, whether a leaf holds the finger, and the view whose menu a rest that is over would open.
#[derive(Clone, Copy, Debug, Default)]
pub struct OlderRouting {
    pub press_kept_by: Option<u64>,
    pub a_leaf_holds_it: bool,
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
            GestureKind::Drag { directions, .. } => Box::new(DragRecognizer { directions }),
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
