use std::cell::Cell;

use host_contract::HostTime;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::animation::motion::{Goal, Segment};
use crate::view_tree::Property;

thread_local! {
    static FRAME_TIME: Cell<Option<Reactive<HostTime>>> = const { Cell::new(None) };
}

/// Makes `frame_time` the frame's time that animated values made from now on read: a kit app's own, set before its
/// set-up and each of its events and frames.
pub fn set_frame_time_for_set_up(frame_time: Reactive<HostTime>) {
    FRAME_TIME.set(Some(frame_time));
}

fn frame_time_for_set_up() -> Reactive<HostTime> {
    FRAME_TIME.get().expect(
        "an animated value is made inside a kit app's set-up, which gives it the frame's time",
    )
}

/// Whether an animated value moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedState {
    /// At rest at its goal.
    Still,
    /// Held by a gesture, at the place the gesture gives.
    Held,
    /// Moving toward its goal.
    Moving,
}

/// Where an animated value is in one frame, and whether it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedNow {
    place: f64,
    state: AnimatedState,
}

/// Whether a gesture holds an animated value, or last let it go.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Free,
    Holding { place: f64 },
    LetGo { place: f64, speed: f64, count: u32 },
}

/// A value that moves toward a goal over the frame's time, set directly by a gesture while one holds it.
///
/// It is read as a property of an `f64` by a group's numbers or a view's drawing, and a view that reads it keeps it, so
/// that the kit asks for frames while it moves (`docs/design/components.md`, "Animation").
#[derive(Clone, Copy, Debug)]
pub struct Animated {
    now: Derived<AnimatedNow>,
    hold: Reactive<Hold>,
}

#[derive(Clone, Copy)]
struct Following {
    segment: Option<Segment>,
    seen_goal: Option<Goal>,
    seen_let_go: u32,
    resting: bool,
}

struct FollowedGoal {
    goal: Goal,
    rests_within: f64,
    frame_time: Reactive<HostTime>,
}

impl FollowedGoal {
    fn follow(&self, following: &mut Following, hold: Hold) -> AnimatedNow {
        if let Hold::Holding { place } = hold {
            following.segment = Some(Segment::at_rest(place));
            following.resting = true;
            return AnimatedNow {
                place,
                state: AnimatedState::Held,
            };
        }
        let mut segment = following
            .segment
            .unwrap_or_else(|| Segment::at_rest(self.goal.place));
        if following.segment.is_none() {
            following.seen_goal = Some(self.goal);
            following.resting = true;
        }
        let let_go = match hold {
            Hold::LetGo {
                place,
                speed,
                count,
            } if count != following.seen_let_go => {
                following.seen_let_go = count;
                Some((place, speed))
            }
            _ => None,
        };
        if let_go.is_some() || following.seen_goal != Some(self.goal) {
            let time = self.frame_time.get();
            let (from, speed) = let_go.unwrap_or_else(|| {
                if following.resting {
                    (segment.goal(), 0.0)
                } else {
                    segment.place_and_speed(time)
                }
            });
            segment = Segment::start(from, speed, self.goal, time, self.rests_within);
            following.seen_goal = Some(self.goal);
            following.resting = false;
        }
        following.segment = Some(segment);
        if following.resting {
            return still_at(segment.goal());
        }
        let time = self.frame_time.get();
        if segment.rests_by(time) {
            following.resting = true;
            return still_at(segment.goal());
        }
        AnimatedNow {
            place: segment.place_and_speed(time).0,
            state: AnimatedState::Moving,
        }
    }
}

const fn still_at(place: f64) -> AnimatedNow {
    AnimatedNow {
        place,
        state: AnimatedState::Still,
    }
}

/// Makes an animated value named `name`, in the current scope, that follows a property's goal: at rest at the goal's
/// place at first, and moving by the goal's motion from where it is, at the speed it has, whenever the goal changes. It
/// rests once it is within `rests_within` of its goal and slower than `rests_within` a second. Panics outside a kit
/// app's set-up.
#[track_caller]
#[must_use]
pub fn animated(name: &'static str, goal: impl Property<Goal>, rests_within: f64) -> Animated {
    let frame_time = frame_time_for_set_up();
    let hold = Reactive::new_for_kit("animated value held", Hold::Free);
    let following = Cell::new(Following {
        segment: None,
        seen_goal: None,
        seen_let_go: 0,
        resting: true,
    });
    let now = derived_for_kit(name, move || {
        let followed = FollowedGoal {
            goal: goal.read_with(|goal| *goal),
            rests_within,
            frame_time,
        };
        let mut kept = following.get();
        let now = followed.follow(&mut kept, hold.get());
        following.set(kept);
        now
    });
    Animated { now, hold }
}

impl Animated {
    /// Where it is in this frame.
    #[must_use]
    pub fn place(self) -> f64 {
        self.now.get().place
    }

    /// Whether it moves in this frame.
    #[must_use]
    pub fn state(self) -> AnimatedState {
        self.now.get().state
    }

    /// Holds it at `place`, as a gesture that has it does.
    pub(crate) fn hold_at(self, place: f64) {
        self.hold.set(Hold::Holding { place });
    }

    /// Lets it go at `place`, moving at `speed` a second, to carry on toward its goal from there.
    pub(crate) fn let_go(self, place: f64, speed: f64) {
        let count = match self.hold.get_untracked_for_kit() {
            Hold::LetGo { count, .. } => count + 1,
            Hold::Free | Hold::Holding { .. } => 1,
        };
        self.hold.set(Hold::LetGo {
            place,
            speed,
            count,
        });
    }
}

impl Property<f64> for Animated {
    fn read_with<R>(&self, read: impl FnOnce(&f64) -> R) -> R {
        read(&self.place())
    }

    fn animated_value(&self) -> Option<Animated> {
        Some(*self)
    }
}
