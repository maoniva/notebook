use std::time::Duration;

use host_contract::{HostTime, PointerEvent, PointerId};

use crate::gesture_values::GestureValuesInEffect;
use crate::gestures::contestant::{Contestant, ContestantKind, OlderRouting};
use crate::gestures::recognizer::{RecognizerAnswer, Touch, TouchPhase};
use crate::gestures::{DragPhase, GestureDrag, GestureKind};
use crate::second_press::PressAt;
use crate::view_tree::Sent;

/// How the contest of the last touch stands, or how it ended, each gesture named by its view and itself, as `card tap`,
/// from the innermost view's out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchOutcome {
    /// The gesture that won.
    pub winner: Option<String>,
    /// Those that were still in the contest as the moment came in which another won or the touch was taken from them all,
    /// by the platform or by a modal overlay that opened, and those whose view went before that.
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

enum Standing<A> {
    Undecided,
    WonBy(Contestant<A>),
    WonByTheOlderRouting,
    TakenAway,
}

/// What a touch just did: its phase, the last event the app was told of it, and when it did it.
#[derive(Clone, Copy, Debug)]
pub struct TouchMoment {
    pub phase: TouchPhase,
    pub event: PointerEvent,
    pub time: HostTime,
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
    values: GestureValuesInEffect,
    went_down: PressAt,
    last_event: PointerEvent,
    last_tap: Option<LastTap>,
    views: Vec<u64>,
    is_a_tap_so_far: bool,
    deciding: Vec<Contestant<A>>,
    cancelled: Vec<String>,
    standing: Standing<A>,
}

impl<A: Clone> Contest<A> {
    /// The contest of the touch `down` that went down at `time`, whose gestures are told apart by `values`.
    pub fn new(
        down: &PointerEvent,
        time: HostTime,
        contestants: Vec<Contestant<A>>,
        values: GestureValuesInEffect,
    ) -> Self {
        let went_down = PressAt {
            time,
            point: down.position,
        };
        let mut views: Vec<u64> = contestants.iter().map(|one| one.view).collect();
        views.dedup();
        Self {
            values,
            went_down,
            last_event: *down,
            last_tap: None,
            views,
            is_a_tap_so_far: true,
            deciding: contestants,
            cancelled: Vec::new(),
            standing: Standing::Undecided,
        }
    }

    /// The contest after the tap `last_tap`, which a double tap follows unless it lies longer before than
    /// `double_click_interval`, or too far off.
    pub fn after(mut self, last_tap: Option<LastTap>, double_click_interval: Duration) -> Self {
        let distance = self.values.double_tap_distance;
        self.last_tap = last_tap
            .filter(|tap| (self.went_down).follows(tap.went_down, double_click_interval, distance));
        self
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
        self.deciding
            .iter()
            .filter_map(|one| one.asks_again_at(self.went_down.time, &self.values))
            .min()
    }

    /// The views of the scrollers still in the contest.
    pub fn scrollers(&self) -> Vec<u64> {
        scrollers_among(&self.deciding)
    }

    /// Asks every recognizer still deciding what it makes of the touch at `moment`, of which the older routing would make
    /// what `older` says. Of those that claim it at once, one that goes first wins, and the innermost otherwise.
    pub fn ask(&mut self, moment: TouchMoment, older: OlderRouting) -> Asked {
        self.last_event = moment.event;
        let touch = self.touch(moment);
        self.is_a_tap_so_far &= touch.may_be_a_tap();
        let mut asked = Asked::default();
        if !self.is_undecided() {
            return asked;
        }
        let mut answered: Vec<(RecognizerAnswer, Contestant<A>)> = Vec::new();
        for mut contestant in std::mem::take(&mut self.deciding) {
            let touch = Touch {
                follows_a_tap: self.follows_a_tap_on(contestant.view),
                ..touch
            };
            answered.push((contestant.answer(&touch, &moment.event, older), contestant));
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

    const fn touch(&self, moment: TouchMoment) -> Touch {
        let TouchMoment { phase, event, time } = moment;
        Touch {
            kind: event.kind,
            phase,
            went_down: self.went_down,
            now: PressAt {
                time,
                point: event.position,
            },
            follows_a_tap: false,
            values: self.values,
        }
    }

    fn follows_a_tap_on(&self, view: u64) -> bool {
        (self.last_tap.as_ref()).is_some_and(|tap| tap.views.contains(&view))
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
            kind: ContestantKind::Declared(gesture, _),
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

    /// The tap this touch was once it lifted, for a double tap to follow: one that won as a tap, or that nothing took
    /// and that never went off or lasted. A double tap is none, so that a third tap begins anew.
    pub fn as_a_tap(&self) -> Option<LastTap> {
        let is_a_tap_s = match &self.standing {
            Standing::Undecided => true,
            Standing::WonBy(winner) => winner.is_a_declared_tap(),
            Standing::WonByTheOlderRouting | Standing::TakenAway => false,
        };
        (is_a_tap_s && self.is_a_tap_so_far).then(|| LastTap {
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
