use std::rc::Rc;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerEvent, PointerId};

use crate::gesture_values::GestureValuesInEffect;
use crate::gestures::contestant::{Contestant, OlderRouting};
use crate::gestures::recognizer::{RecognizerAnswer, SecondFinger, Touch, TouchPhase};
use crate::gestures::two_fingers::FingerBeside;
use crate::gestures::{Gesture, GesturePhase};
use crate::second_press::PointerAt;
use crate::view_tree::Sent;

/// How the contest of the last touch stands, or how it ended, each gesture named by its view and itself, as `card tap`,
/// from the innermost view's out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchOutcome {
    /// The gesture that won.
    pub winner: Option<String>,
    /// The one declared to run together with it that won too.
    pub beside: Option<String>,
    /// Those that were still in the contest as the moment came in which another won or the touch was taken from them all,
    /// by the platform or by a modal overlay that opened, and those whose view went before that.
    pub cancelled: Vec<String>,
    /// Those that are still deciding, as one declared to run together with the winner may be.
    pub deciding: Vec<String>,
}

/// The touch before, when it was a tap: when and where it went down, and the views whose gestures took part in it.
#[derive(Clone, Debug)]
pub struct LastTap {
    went_down: PointerAt,
    views: Vec<u64>,
}

pub(super) struct Winner<A> {
    pub(super) contestant: Contestant<A>,
    pub(super) follows: bool,
}

enum Standing<A> {
    Undecided,
    WonBy(Winner<A>, Option<Winner<A>>),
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

/// What asking a contest's recognizers came to.
pub struct Asked<A> {
    /// Whether a declared gesture won just now.
    pub declared_gesture_won: bool,
    /// What those that won just now send.
    pub sent: Vec<Sent<A>>,
    /// Those that won just now and take the second finger's touch too, and whether each follows the two.
    pub won_two_fingers: Vec<(Rc<Gesture<A>>, bool)>,
    /// The scrollers that are out of the contest since, by their views.
    pub scrollers_out: Vec<u64>,
}

impl<A> Default for Asked<A> {
    fn default() -> Self {
        Self {
            declared_gesture_won: false,
            sent: Vec::new(),
            won_two_fingers: Vec::new(),
            scrollers_out: Vec::new(),
        }
    }
}

/// The contest between the recognizers of one touch, from the innermost view's out.
pub struct Contest<A> {
    values: GestureValuesInEffect,
    went_down: PointerAt,
    last: TouchMoment,
    last_tap: Option<LastTap>,
    pub(super) finger_beside: Option<FingerBeside<A>>,
    views: Vec<u64>,
    is_a_tap_so_far: bool,
    has_gone_the_drag_distance: bool,
    pub(super) deciding: Vec<Contestant<A>>,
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
        let went_down = PointerAt {
            time,
            point: down.position,
        };
        let mut views: Vec<u64> = contestants.iter().map(|one| one.view).collect();
        views.dedup();
        Self {
            values,
            went_down,
            last: TouchMoment {
                phase: TouchPhase::WentDown,
                event: *down,
                time,
            },
            last_tap: None,
            finger_beside: None,
            views,
            is_a_tap_so_far: true,
            has_gone_the_drag_distance: false,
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
        self.last.event.pointer == pointer
    }

    pub const fn last_event(&self) -> &PointerEvent {
        &self.last.event
    }

    pub const fn is_undecided(&self) -> bool {
        matches!(self.standing, Standing::Undecided)
    }

    /// Whether a scroller of the platform's waits, since a declared gesture may still win. One for two fingers holds it up
    /// only until this finger has gone the drag distance, since a second may never come.
    pub fn a_declared_gesture_decides(&self) -> bool {
        self.is_undecided()
            && (self.deciding.iter()).any(|one| {
                one.is_declared()
                    && !(self.has_gone_the_drag_distance && one.gesture_of_two_fingers().is_some())
            })
    }

    pub const fn is_won_by_a_declared_gesture(&self) -> bool {
        matches!(&self.standing, Standing::WonBy(winner, _) if winner.contestant.is_declared())
    }

    /// When a recognizer wants to be asked again though the touch does nothing.
    pub fn asks_again_at(&self) -> Option<HostTime> {
        self.deciding
            .iter()
            .filter_map(|one| one.asks_again_at(self.went_down.time, &self.values))
            .min()
    }

    /// The views of the scrollers still in the contest.
    pub fn scrollers(&self) -> Vec<u64> {
        scrollers_among(&self.deciding)
    }

    /// Notes what the touch did last.
    pub fn note(&mut self, moment: TouchMoment) {
        self.last = moment;
        let touch = self.touch();
        self.is_a_tap_so_far &= touch.may_be_a_tap();
        self.has_gone_the_drag_distance |= touch.has_gone_the_drag_distance();
    }

    /// Asks every recognizer still deciding what it makes of the touch as last noted, of which the older routing would
    /// make what `older` says. Of those that claim it at once, one that goes first wins, and the innermost otherwise, and
    /// with it one that runs together with it. A gesture that `follows_another_touch` wins this one and sends nothing of
    /// it.
    pub fn ask(
        &mut self,
        older: OlderRouting,
        follows_another_touch: impl Fn(&Contestant<A>) -> bool,
    ) -> Asked<A> {
        let mut answered: Vec<(RecognizerAnswer, Contestant<A>)> = Vec::new();
        for mut contestant in std::mem::take(&mut self.deciding) {
            let touch = self.touch_for(&contestant);
            let answer = contestant.answer(&touch, &self.last.event, older);
            answered.push((answer, contestant));
        }
        let mut asked = Asked::default();
        while let Some(place) = place_of_winner(&answered) {
            let (_, winner) = answered.remove(place);
            let losers = answered.extract_if(.., |(_, one)| !one.runs_together_with(&winner));
            let losers: Vec<Contestant<A>> = losers.map(|(_, loser)| loser).collect();
            asked.scrollers_out.extend(self.cancel(&losers));
            asked.declared_gesture_won |= winner.is_declared();
            let follows = winner.is_following() && !follows_another_touch(&winner);
            let of_two_fingers = winner.gesture_of_two_fingers().cloned();
            asked
                .won_two_fingers
                .extend(of_two_fingers.map(|gesture| (gesture, follows)));
            if (follows || !winner.is_following()) && self.views.contains(&winner.view) {
                asked
                    .sent
                    .extend(winner.sends(GesturePhase::Began, &self.touch_for(&winner)));
            }
            self.let_win(winner, follows);
        }
        let (out, deciding): (Vec<_>, Vec<_>) = answered
            .into_iter()
            .partition(|(answer, _)| *answer == RecognizerAnswer::NotMine);
        self.deciding = deciding.into_iter().map(|(_, one)| one).collect();
        let out: Vec<Contestant<A>> = out.into_iter().map(|(_, one)| one).collect();
        asked.scrollers_out.extend(scrollers_among(&out));
        asked
    }

    pub(super) fn let_win(&mut self, contestant: Contestant<A>, follows: bool) {
        let winner = Winner {
            contestant,
            follows,
        };
        if let Standing::WonBy(_, beside) = &mut self.standing {
            *beside = Some(winner);
        } else {
            self.standing = Standing::WonBy(winner, None);
        }
    }

    pub(super) fn cancel(&mut self, losers: &[Contestant<A>]) -> Vec<u64> {
        let scrollers = scrollers_among(losers);
        self.cancelled.extend(losers.iter().map(Contestant::name));
        scrollers
    }

    pub(super) fn winners(&self) -> impl Iterator<Item = &Winner<A>> {
        let (first, beside) = match &self.standing {
            Standing::WonBy(first, beside) => (Some(first), beside.as_ref()),
            _ => (None, None),
        };
        first.into_iter().chain(beside)
    }

    pub(super) fn winners_mut(&mut self) -> impl Iterator<Item = &mut Winner<A>> {
        let (first, beside) = match &mut self.standing {
            Standing::WonBy(first, beside) => (Some(first), beside.as_mut()),
            _ => (None, None),
        };
        first.into_iter().chain(beside)
    }

    /// Whether the gesture of `contestant` won this touch and follows it.
    pub fn is_followed_by_the_gesture_of(&self, contestant: &Contestant<A>) -> bool {
        self.winners()
            .any(|winner| winner.follows && winner.contestant.shares_its_gesture_with(contestant))
    }

    const fn touch(&self) -> Touch {
        let TouchMoment { phase, event, time } = self.last;
        Touch {
            kind: event.kind,
            phase,
            went_down: self.went_down,
            now: PointerAt {
                time,
                point: event.position,
            },
            follows_a_tap: false,
            second_finger: None,
            values: self.values,
        }
    }

    fn touch_for(&self, contestant: &Contestant<A>) -> Touch {
        Touch {
            follows_a_tap: self.follows_a_tap_on(contestant.view),
            second_finger: self.second_finger_for(contestant),
            ..self.touch()
        }
    }

    fn second_finger_for(&self, contestant: &Contestant<A>) -> Option<SecondFinger> {
        (self.finger_beside.as_ref())
            .filter(|beside| beside.may_be_taken_by(contestant))
            .map(|beside| beside.finger)
    }

    pub(super) const fn is_at(&self) -> Point {
        self.last.event.position
    }

    fn follows_a_tap_on(&self, view: u64) -> bool {
        (self.last_tap.as_ref()).is_some_and(|tap| tap.views.contains(&view))
    }

    fn cancel_the_rest(&mut self) {
        let losers = std::mem::take(&mut self.deciding);
        self.cancel(&losers);
    }

    /// The platform or a modal overlay takes the touch away from every gesture that has not won it.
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

    /// What the gestures that won and follow the touch send at the moment `phase` of it.
    pub fn sent_by_winners(&self, phase: GesturePhase) -> Vec<Sent<A>> {
        self.winners()
            .filter(|winner| winner.follows && self.views.contains(&winner.contestant.view))
            .filter_map(|Winner { contestant, .. }| {
                contestant.sends(phase, &self.touch_for(contestant))
            })
            .collect()
    }

    /// The tap this touch was once it lifted, for a double tap to follow: one that won as a tap, or that nothing took
    /// and that never went off or lasted. A double tap is none, so that a third tap begins anew.
    pub fn as_a_tap(&self) -> Option<LastTap> {
        let is_a_tap_s = match &self.standing {
            Standing::Undecided => true,
            Standing::WonBy(winner, _) => winner.contestant.is_a_declared_tap(),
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
                Standing::WonBy(winner, _) => Some(winner.contestant.name()),
                Standing::WonByTheOlderRouting => Some("older routing".to_owned()),
                Standing::Undecided | Standing::TakenAway => None,
            },
            beside: (self.winners().nth(1)).map(|winner| winner.contestant.name()),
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
