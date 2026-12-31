use std::rc::Rc;
use std::time::Duration;

use host_contract::{HostTime, PointerEvent, PointerId, ScrollAxis};

use crate::gestures::recognizer::{
    DoubleTapRecognizer, DragRecognizer, GestureValues, HoldRecognizer, OlderPressRecognizer,
    Recognizer, RecognizerAnswer, TapRecognizer, Touch, TouchPhase,
};
use crate::gestures::{DragPhase, Gesture, GestureDrag, GestureKind};
use crate::second_press::PressAt;
use crate::view_tree::Sent;

/// How the contest of the last touch stands, or how it ended, each gesture named by its view and itself, as `card tap`,
/// from the innermost view's out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchOutcome {
    /// The gesture that won.
    pub winner: Option<String>,
    /// Those that were still in the contest as the moment came in which another won or the platform took the touch away.
    pub cancelled: Vec<String>,
    /// Those that are still deciding.
    pub deciding: Vec<String>,
}

/// The touch before, when it was a tap: when and where it went down, and the views whose gestures took part in it.
#[derive(Clone, Debug)]
pub struct LastTap {
    went_down: PressAt,
    views: Vec<u64>,
}

/// Whose gesture a contestant is.
pub enum ContestantKind<A> {
    /// One a view declares.
    Declared(Rc<Gesture<A>>),
    /// The drag of a scroller the kit scrolls itself.
    Scroller,
    /// A press of a view that still takes its touches by the kit's older routing.
    OlderPress,
}

/// A recognizer in a contest, with the view it is of.
pub struct Contestant<A> {
    view: u64,
    view_name: String,
    kind: ContestantKind<A>,
    recognizer: Box<dyn Recognizer>,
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
            kind: ContestantKind::Declared(Rc::clone(gesture)),
            recognizer,
        }
    }

    pub fn scroller(view: u64, view_name: String, axis: ScrollAxis) -> Self {
        Self {
            view,
            view_name,
            kind: ContestantKind::Scroller,
            recognizer: Box::new(DragRecognizer::along(axis)),
        }
    }

    pub fn older_press(view: u64, view_name: String) -> Self {
        Self {
            view,
            view_name,
            kind: ContestantKind::OlderPress,
            recognizer: Box::new(OlderPressRecognizer),
        }
    }

    pub const fn is_declared(&self) -> bool {
        matches!(self.kind, ContestantKind::Declared(_))
    }

    const fn is_scroller(&self) -> bool {
        matches!(self.kind, ContestantKind::Scroller)
    }

    fn goes_first(&self) -> bool {
        matches!(&self.kind, ContestantKind::Declared(gesture) if gesture.goes_first)
    }

    fn may_win_now(&self) -> bool {
        match &self.kind {
            ContestantKind::Declared(gesture) => {
                gesture.only_while.as_ref().is_none_or(|holds| holds())
            }
            ContestantKind::Scroller | ContestantKind::OlderPress => true,
        }
    }

    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        match self.recognizer.answer(touch) {
            RecognizerAnswer::Mine if !self.may_win_now() => RecognizerAnswer::NotMine,
            answer => answer,
        }
    }

    fn name(&self) -> String {
        let gesture = match &self.kind {
            ContestantKind::Declared(gesture) => gesture.kind.words(),
            ContestantKind::Scroller => "scroll",
            ContestantKind::OlderPress => "press",
        };
        format!("{} {gesture}", self.view_name)
    }
}

enum Standing<A> {
    Undecided,
    WonBy(Contestant<A>),
    WonByTheOlderRouting,
    TakenAway,
}

/// What asking a contest's recognizers came to: whether a declared gesture won just now, and the scrollers that are out
/// of it, by their views.
#[derive(Debug, Default)]
pub struct Asked {
    pub declared_gesture_won: bool,
    pub scrollers_out: Vec<u64>,
}

/// The contest between the recognizers of one touch, from the innermost view's out.
pub struct Contest<A> {
    went_down: PressAt,
    last_event: PointerEvent,
    last_tap: Option<LastTap>,
    views: Vec<u64>,
    deciding: Vec<Contestant<A>>,
    cancelled: Vec<String>,
    standing: Standing<A>,
}

impl<A: Clone> Contest<A> {
    /// The contest of the touch `down` that went down at `time`, after the tap `last_tap`, unless that lies too long
    /// before, by `double_click_interval`, or too far off.
    pub fn new(
        down: &PointerEvent,
        time: HostTime,
        contestants: Vec<Contestant<A>>,
        last_tap: Option<LastTap>,
        double_click_interval: Duration,
    ) -> Self {
        let went_down = PressAt {
            time,
            point: down.position,
        };
        let distance = GestureValues::of(down.kind).double_tap_distance;
        let mut views: Vec<u64> = contestants.iter().map(|one| one.view).collect();
        views.dedup();
        Self {
            went_down,
            last_event: *down,
            last_tap: last_tap
                .filter(|tap| went_down.follows(tap.went_down, double_click_interval, distance)),
            views,
            deciding: contestants,
            cancelled: Vec::new(),
            standing: Standing::Undecided,
        }
    }

    pub fn is_of(&self, pointer: PointerId) -> bool {
        self.last_event.pointer == pointer
    }

    pub const fn last_event(&self) -> &PointerEvent {
        &self.last_event
    }

    pub const fn is_undecided(&self) -> bool {
        matches!(self.standing, Standing::Undecided)
    }

    /// Whether a declared gesture may still win.
    pub fn a_declared_gesture_decides(&self) -> bool {
        self.is_undecided() && self.deciding.iter().any(Contestant::is_declared)
    }

    pub const fn is_won_by_a_declared_gesture(&self) -> bool {
        matches!(&self.standing, Standing::WonBy(winner) if winner.is_declared())
    }

    /// When a recognizer wants to be asked again though the touch does nothing.
    pub fn asks_again_at(&self) -> Option<HostTime> {
        if !self.is_undecided() {
            return None;
        }
        let values = GestureValues::of(self.last_event.kind);
        self.deciding
            .iter()
            .filter_map(|one| one.recognizer.asks_again_at(self.went_down.time, &values))
            .min()
    }

    /// Asks every recognizer still deciding what it makes of the touch, which just did `phase` with `event` at `time`.
    /// Of those that claim it at once, one that goes first wins, and the innermost otherwise.
    pub fn ask(&mut self, phase: TouchPhase, event: &PointerEvent, time: HostTime) -> Asked {
        self.last_event = *event;
        let mut asked = Asked::default();
        if !self.is_undecided() {
            return asked;
        }
        let mut answered: Vec<(RecognizerAnswer, Contestant<A>)> = Vec::new();
        for mut contestant in std::mem::take(&mut self.deciding) {
            let touch = self.touch_for(&contestant, phase, time);
            answered.push((contestant.answer(&touch), contestant));
        }
        if let Some(winner) = place_of_winner(&answered) {
            let (_, winner) = answered.remove(winner);
            asked.declared_gesture_won = winner.is_declared();
            self.standing = Standing::WonBy(winner);
            self.deciding = answered.into_iter().map(|(_, loser)| loser).collect();
            asked.scrollers_out = scrollers_among(&self.deciding);
            self.cancel_the_rest();
            return asked;
        }
        let (out, deciding): (Vec<_>, Vec<_>) = answered
            .into_iter()
            .partition(|(answer, _)| *answer == RecognizerAnswer::NotMine);
        self.deciding = deciding.into_iter().map(|(_, one)| one).collect();
        let out: Vec<Contestant<A>> = out.into_iter().map(|(_, one)| one).collect();
        asked.scrollers_out = scrollers_among(&out);
        asked
    }

    fn touch_for(&self, contestant: &Contestant<A>, phase: TouchPhase, time: HostTime) -> Touch {
        Touch {
            kind: self.last_event.kind,
            phase,
            went_down: self.went_down,
            now: PressAt {
                time,
                point: self.last_event.position,
            },
            follows_a_tap: (self.last_tap.as_ref())
                .is_some_and(|tap| tap.views.contains(&contestant.view)),
            values: GestureValues::of(self.last_event.kind),
        }
    }

    fn cancel_the_rest(&mut self) {
        let losers = self.deciding.drain(..);
        self.cancelled.extend(losers.map(|loser| loser.name()));
    }

    /// The platform takes the touch away.
    pub fn take_away(&mut self) {
        if self.is_undecided() {
            self.standing = Standing::TakenAway;
        }
        self.cancel_the_rest();
    }

    /// A gesture of the kit's older routing took the touch while the recognizers were deciding.
    pub fn lose_to_the_older_routing(&mut self) {
        self.standing = Standing::WonByTheOlderRouting;
        self.cancel_the_rest();
    }

    /// Drops the gestures of views that `is_there` says are gone or out of reach. A winner of one keeps the touch and
    /// sends nothing more.
    pub fn drop_views_gone(&mut self, is_there: impl Fn(u64) -> bool) {
        for gone in self.deciding.extract_if(.., |one| !is_there(one.view)) {
            self.cancelled.push(gone.name());
        }
        self.views.retain(|view| is_there(*view));
    }

    /// What the winning gesture sends as it wins, or, for a drag, at the moment `phase` of it.
    pub fn sent_by_winner(&self, phase: DragPhase) -> Option<Sent<A>> {
        let Standing::WonBy(Contestant {
            view,
            kind: ContestantKind::Declared(gesture),
            ..
        }) = &self.standing
        else {
            return None;
        };
        if !self.views.contains(view) {
            return None;
        }
        match &gesture.kind {
            GestureKind::Tap(sent) | GestureKind::DoubleTap(sent) | GestureKind::Hold(sent) => {
                (phase == DragPhase::Began).then(|| sent.clone())
            }
            GestureKind::Drag { sends, .. } => Some(sends(GestureDrag {
                phase,
                went_down_at: self.went_down.point,
                position: self.last_event.position,
            })),
        }
    }

    /// The tap this touch was as it lifted at `time`, for a double tap to follow: one that won as a tap, or that
    /// nothing took. A double tap is none, so that a third tap begins anew.
    pub fn as_a_tap(&self, time: HostTime) -> Option<LastTap> {
        let is_a_tap_s = match &self.standing {
            Standing::Undecided => true,
            Standing::WonBy(winner) => {
                matches!(&winner.kind, ContestantKind::Declared(gesture)
                    if matches!(gesture.kind, GestureKind::Tap(_)))
            }
            Standing::WonByTheOlderRouting | Standing::TakenAway => false,
        };
        let touch = Touch {
            kind: self.last_event.kind,
            phase: TouchPhase::Lifted,
            went_down: self.went_down,
            now: PressAt {
                time,
                point: self.last_event.position,
            },
            follows_a_tap: false,
            values: GestureValues::of(self.last_event.kind),
        };
        (is_a_tap_s && touch.may_be_a_tap()).then(|| LastTap {
            went_down: self.went_down,
            views: self.views.clone(),
        })
    }

    pub fn outcome(&self) -> TouchOutcome {
        TouchOutcome {
            winner: match &self.standing {
                Standing::WonBy(winner) => Some(winner.name()),
                Standing::WonByTheOlderRouting => Some("older routing".to_owned()),
                Standing::Undecided | Standing::TakenAway => None,
            },
            cancelled: self.cancelled.clone(),
            deciding: self.deciding.iter().map(Contestant::name).collect(),
        }
    }
}

fn place_of_winner<A>(answered: &[(RecognizerAnswer, Contestant<A>)]) -> Option<usize> {
    let claims = |one: &(RecognizerAnswer, Contestant<A>)| one.0 == RecognizerAnswer::Mine;
    answered
        .iter()
        .position(|one| claims(one) && one.1.goes_first())
        .or_else(|| answered.iter().position(claims))
}

fn scrollers_among<A>(contestants: &[Contestant<A>]) -> Vec<u64> {
    (contestants.iter())
        .filter(|one| one.is_scroller())
        .map(|one| one.view)
        .collect()
}
