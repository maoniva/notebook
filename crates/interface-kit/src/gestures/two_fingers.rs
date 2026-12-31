use std::rc::Rc;

use geometry::Point;
use host_contract::PointerId;

use crate::gestures::Gesture;
use crate::gestures::contest::Contest;
use crate::gestures::contestant::Contestant;
use crate::gestures::recognizer::SecondFinger;

/// Another finger that is down beside the one of a contest, and the gestures that may take both.
pub struct FingerBeside<A> {
    pub pointer: PointerId,
    pub finger: SecondFinger,
    gestures: Vec<Rc<Gesture<A>>>,
}

impl<A> FingerBeside<A> {
    pub fn may_be_taken_by(&self, contestant: &Contestant<A>) -> bool {
        self.gestures
            .iter()
            .any(|gesture| contestant.is_of(gesture))
    }
}

impl<A: Clone> Contest<A> {
    fn gestures_of_two_fingers(&self) -> Vec<Rc<Gesture<A>>> {
        let winners = self
            .winners()
            .filter(|winner| winner.follows)
            .map(|winner| &winner.contestant);
        (self.deciding.iter())
            .chain(winners)
            .filter_map(|one| one.gesture_of_two_fingers().cloned())
            .collect()
    }

    fn may_share_a_gesture_with(&self, other: &Self) -> bool {
        let gestures = other.gestures_of_two_fingers();
        self.finger_beside.is_none()
            && (self.deciding.iter()).any(|one| gestures.iter().any(|gesture| one.is_of(gesture)))
    }

    fn stand_beside(&mut self, pointer: PointerId, was_at: Point) {
        self.finger_beside = Some(FingerBeside {
            pointer,
            finger: SecondFinger {
                own_was_at: self.is_at(),
                was_at,
                now_at: was_at,
            },
            gestures: Vec::new(),
        });
    }

    /// `gesture`, which takes both fingers, claimed the other's touch, and so wins this one. It `follows` this one
    /// if it follows the other's.
    pub fn win_with_the_other_finger(&mut self, gesture: &Rc<Gesture<A>>, follows: bool) {
        let Some(place) = self.deciding.iter().position(|one| one.is_of(gesture)) else {
            return;
        };
        let winner = self.deciding.remove(place);
        let losers: Vec<Contestant<A>> = self
            .deciding
            .extract_if(.., |one| !one.runs_together_with(&winner))
            .collect();
        self.let_win(winner, follows);
        self.cancel(&losers);
    }

    fn let_go_of_finger_beside(&mut self) {
        self.finger_beside = None;
        for winner in self.winners_mut() {
            winner.follows &= winner.contestant.gesture_of_two_fingers().is_none();
        }
    }
}

/// Has the last of `contests`, whose finger went down just now, share the gestures of two fingers with the latest other
/// that may take one with it.
pub fn pair_the_last<A: Clone>(contests: &mut [Contest<A>]) {
    let Some((last, others)) = contests.split_last_mut() else {
        return;
    };
    let Some(other) = (others.iter_mut().rev()).find(|other| other.may_share_a_gesture_with(last))
    else {
        return;
    };
    other.stand_beside(last.last_event().pointer, last.is_at());
    last.stand_beside(other.last_event().pointer, other.is_at());
}

/// Tells the contest at `place` where the finger beside its own is, and which gestures may still take both.
pub fn hear_of_finger_beside<A: Clone>(contests: &mut [Contest<A>], place: usize) {
    let Some(other) = place_of_contest_beside(contests, place) else {
        return;
    };
    let (now_at, gestures) = (
        contests[other].is_at(),
        contests[other].gestures_of_two_fingers(),
    );
    if let Some(beside) = &mut contests[place].finger_beside {
        beside.finger.now_at = now_at;
        beside.gestures = gestures;
    }
}

/// The place of the contest whose finger is beside that of the contest at `place`.
pub fn place_of_contest_beside<A: Clone>(contests: &[Contest<A>], place: usize) -> Option<usize> {
    let pointer = contests[place].finger_beside.as_ref()?.pointer;
    contests.iter().position(|contest| contest.is_of(pointer))
}

/// Ends the contest of `pointer`, which is down no more, and every gesture that took another finger with it.
pub fn end_contest_of<A: Clone>(contests: &mut Vec<Contest<A>>, pointer: PointerId) {
    contests.retain(|contest| !contest.is_of(pointer));
    let beside = |contest: &&mut Contest<A>| {
        (contest.finger_beside.as_ref()).is_some_and(|beside| beside.pointer == pointer)
    };
    for contest in contests.iter_mut().filter(beside) {
        contest.let_go_of_finger_beside();
    }
}
