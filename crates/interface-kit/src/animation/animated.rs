use std::cell::Cell;

use host_contract::HostTime;
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::animation::motion::{AnimatedMove, Goal};
use crate::view_tree::Property;

thread_local! {
    static FRAME_TIME: Cell<Option<Reactive<HostTime>>> = const { Cell::new(None) };
    static EVENT_TIME: Cell<Option<(Reactive<HostTime>, HostTime)>> = const { Cell::new(None) };
}

/// Makes `frame_time` the frame's time that animated values made from now on read, and `now` the time of the event or
/// frame being handled: a kit app's own, set before its set-up and each of its events and frames. A move that an event
/// starts starts at the event's time, though the frame's time, which changes only with a frame, is earlier.
pub fn set_current_frame_time(frame_time: Reactive<HostTime>, now: HostTime) {
    FRAME_TIME.set(Some(frame_time));
    EVENT_TIME.set(Some((frame_time, now)));
}

/// Runs `set_up` with `frame_time` the frame's time that the animated values it makes read, and `now` the time of the
/// event or frame, and then puts back the kit app's own.
pub fn with_frame_time<R>(
    frame_time: Reactive<HostTime>,
    now: HostTime,
    set_up: impl FnOnce() -> R,
) -> R {
    let own_frame_time = FRAME_TIME.replace(Some(frame_time));
    let own_event_time = EVENT_TIME.replace(Some((frame_time, now)));
    let made = set_up();
    FRAME_TIME.set(own_frame_time);
    EVENT_TIME.set(own_event_time);
    made
}

/// The time of the event or frame the kit app is handling, for a leaf that keeps a
/// control, such as a menu, that takes the time of each event; before any, the start of the host's clock.
pub fn current_event_time() -> HostTime {
    EVENT_TIME
        .get()
        .map_or_else(HostTime::default, |(_, now)| now)
}

fn current_frame_time() -> Reactive<HostTime> {
    FRAME_TIME.get().expect(
        "an animated value is made inside a kit app's set-up, which gives it the frame's time",
    )
}

fn start_time(frame_time: Reactive<HostTime>) -> HostTime {
    let frame = frame_time.get();
    match EVENT_TIME.get() {
        Some((of, now)) if of == frame_time && now > frame => now,
        _ => frame,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimatedState {
    Still,
    Held,
    Moving,
}

/// Where an animated value is in one frame, and whether it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedNow {
    place: f64,
    rest_place: f64,
    state: AnimatedState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Free,
    Holding {
        place: f64,
        releases: u32,
    },
    LetGo {
        place: f64,
        speed: f64,
        releases: u32,
    },
}

impl Hold {
    const fn releases(self) -> u32 {
        match self {
            Self::Free => 0,
            Self::Holding { releases, .. } | Self::LetGo { releases, .. } => releases,
        }
    }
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
    animated_move: Option<AnimatedMove>,
    seen_goal: Option<Goal>,
    seen_releases: u32,
    resting: bool,
}

struct FollowedGoal {
    goal: Goal,
    rests_within: f64,
    frame_time: Reactive<HostTime>,
}

impl FollowedGoal {
    fn follow(&self, following: &mut Following, hold: Hold) -> AnimatedNow {
        if let Hold::Holding { place, .. } = hold {
            following.animated_move = Some(AnimatedMove::at_rest(place));
            following.resting = true;
            return AnimatedNow {
                place,
                rest_place: self.goal.place,
                state: AnimatedState::Held,
            };
        }
        let mut animated_move = following
            .animated_move
            .unwrap_or_else(|| AnimatedMove::at_rest(self.goal.place));
        if following.animated_move.is_none() {
            following.seen_goal = Some(self.goal);
            following.resting = true;
        }
        let let_go = match hold {
            Hold::LetGo {
                place,
                speed,
                releases,
            } if releases != following.seen_releases => {
                following.seen_releases = releases;
                Some((place, speed))
            }
            _ => None,
        };
        if let_go.is_some() || following.seen_goal != Some(self.goal) {
            let time = start_time(self.frame_time);
            let (from, speed) = let_go.unwrap_or_else(|| {
                if following.resting {
                    (animated_move.goal(), 0.0)
                } else {
                    animated_move.place_and_speed(time)
                }
            });
            animated_move = AnimatedMove::start(from, speed, self.goal, time, self.rests_within);
            following.seen_goal = Some(self.goal);
            following.resting = false;
        }
        following.animated_move = Some(animated_move);
        if following.resting {
            return still_at(animated_move.goal());
        }
        let time = self.frame_time.get();
        if animated_move.rests_by(time) {
            following.resting = true;
            return still_at(animated_move.goal());
        }
        AnimatedNow {
            place: animated_move.place_and_speed(time).0,
            rest_place: animated_move.goal(),
            state: AnimatedState::Moving,
        }
    }
}

const fn still_at(place: f64) -> AnimatedNow {
    AnimatedNow {
        place,
        rest_place: place,
        state: AnimatedState::Still,
    }
}

/// Makes an animated value named `name`, in the current scope, that follows a property's goal.
///
/// It is at rest at the goal's place at first, and moves by the goal's motion from where it is, at the speed it has,
/// whenever the goal changes. It rests once it is within `rests_within` of its goal and slower than `rests_within` a
/// second, and a minute after it began to move at the latest; a settle rests as it first reaches its goal, however fast
/// it then moves, or at once where it starts within `rests_within` of it and slower than `rests_within` a second. It is
/// made in a kit app's set-up, and reads the frame's time of the kit app on its thread that last set it up, handled an
/// event or drew a frame; it panics on a thread where no kit app has done any of these.
#[track_caller]
#[must_use]
pub fn animated(name: &'static str, goal: impl Property<Goal>, rests_within: f64) -> Animated {
    let frame_time = current_frame_time();
    let hold = Reactive::new_for_kit("animated value held", Hold::Free);
    let following = Cell::new(Following {
        animated_move: None,
        seen_goal: None,
        seen_releases: 0,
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

    pub(crate) fn rest_place(self) -> f64 {
        self.now.get().rest_place
    }

    pub(crate) fn state(self) -> AnimatedState {
        self.now.get().state
    }

    /// Whether it is held or moving in this frame.
    #[must_use]
    pub fn is_running(self) -> bool {
        self.state() != AnimatedState::Still
    }

    pub(crate) fn is(self, other: Self) -> bool {
        self.hold == other.hold
    }

    pub(crate) fn hold_at(self, place: f64) {
        let releases = self.hold.get_untracked_for_kit().releases();
        self.hold.set(Hold::Holding { place, releases });
    }

    pub(crate) fn let_go_if_held(self) {
        if self.hold.is_live()
            && let Hold::Holding { place, .. } = self.hold.get_untracked_for_kit()
        {
            self.let_go(place, 0.0);
        }
    }

    pub(crate) fn let_go(self, place: f64, speed: f64) {
        let releases = self.hold.get_untracked_for_kit().releases() + 1;
        self.hold.set(Hold::LetGo {
            place,
            speed,
            releases,
        });
    }
}

impl Property<f64> for Animated {
    fn read_with<R>(&self, read: impl FnOnce(&f64) -> R) -> R {
        read(&self.place())
    }

    fn read_at_rest_with<R>(&self, read: impl FnOnce(&f64) -> R) -> Option<R> {
        Some(read(&self.rest_place()))
    }

    fn animated_value(&self) -> Option<Animated> {
        Some(*self)
    }
}
