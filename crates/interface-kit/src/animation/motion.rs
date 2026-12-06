use std::time::Duration;

use host_contract::HostTime;

use crate::eased::Ease;
use crate::spring_value::{SpringTimes, spring_bound_and_rate, spring_motion};

const LEAST_RESTS_WITHIN: f64 = 1e-9;
const LONGEST_MOVE_SECONDS: f64 = 60.0;

/// How a coast slows down: its distance left shrinks to a share 1/e of itself in each time constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CoastTimes {
    /// The time constant, in milliseconds.
    pub time_constant_millis: u16,
}

impl CoastTimes {
    /// Where a coast from `place` at `speed` a second comes to rest.
    #[must_use]
    pub fn resting_place(self, place: f64, speed: f64) -> f64 {
        speed.mul_add(self.time_constant_seconds(), place)
    }

    fn time_constant_seconds(self) -> f64 {
        f64::from(self.time_constant_millis) / 1000.0
    }
}

/// How an animated value moves to its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// Over a set time, by an easing.
    Eased(Ease),
    /// On a damped spring, keeping the speed it has.
    Spring(SpringTimes),
    /// Slowing down from a starting speed, the one that brings it to rest at its goal.
    Coast(CoastTimes),
}

/// Where an animated value goes, and how it gets there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    /// The place it comes to rest at.
    pub place: f64,
    /// How it moves there.
    pub motion: Motion,
}

/// One move of an animated value, worked out in closed form from where, when and how fast it started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedMove {
    from: f64,
    speed: f64,
    goal: f64,
    motion: Motion,
    started_at: HostTime,
    rests_at: HostTime,
}

impl AnimatedMove {
    /// A value at rest at `place`.
    pub const fn at_rest(place: f64) -> Self {
        Self {
            from: place,
            speed: 0.0,
            goal: place,
            motion: Motion::Coast(CoastTimes {
                time_constant_millis: 0,
            }),
            started_at: HostTime(Duration::ZERO),
            rests_at: HostTime(Duration::ZERO),
        }
    }

    /// A move from `from` at `speed` a second toward `goal`, starting at `time`, that rests once it is within
    /// `rests_within` of its goal and slower than `rests_within` a second, and a minute after `time` at the latest.
    pub fn start(from: f64, speed: f64, goal: Goal, time: HostTime, rests_within: f64) -> Self {
        let mut animated_move = Self {
            from,
            speed,
            goal: goal.place,
            motion: goal.motion,
            started_at: time,
            rests_at: time,
        };
        animated_move.rests_at = HostTime(time.0 + animated_move.time_to_rest(rests_within));
        animated_move
    }

    /// The place it rests at.
    pub const fn goal(&self) -> f64 {
        self.goal
    }

    /// Whether it is at rest at `time`.
    pub fn rests_by(&self, time: HostTime) -> bool {
        time >= self.rests_at
    }

    /// Where it is at `time`, and how fast it moves then, a second.
    pub fn place_and_speed(&self, time: HostTime) -> (f64, f64) {
        if self.rests_by(time) {
            return (self.goal, 0.0);
        }
        let seconds = time.0.saturating_sub(self.started_at.0).as_secs_f64();
        let away = self.from - self.goal;
        match self.motion {
            Motion::Eased(ease) => self.eased(ease, seconds),
            Motion::Spring(times) => {
                let (away, speed) = spring_motion(away, self.speed, seconds, times);
                (self.goal + away, speed)
            }
            Motion::Coast(times) => {
                let constant = times.time_constant_seconds();
                let left = away * (-seconds / constant).exp();
                (self.goal + left, -left / constant)
            }
        }
    }

    fn eased(&self, ease: Ease, seconds: f64) -> (f64, f64) {
        let length = f64::from(ease.millis) / 1000.0;
        let share = seconds / length;
        let distance = self.goal - self.from;
        let carried = self.carried_speed_term(ease, length);
        let left_share = 1.0 - share;
        let place = distance.mul_add(
            ease.easing.at(share),
            (carried * share * left_share).mul_add(left_share, self.from),
        );
        let speed = carried.mul_add(
            left_share * 3.0f64.mul_add(-share, 1.0),
            distance * ease.easing.slope_at(share),
        ) / length;
        (place, speed)
    }

    fn carried_speed_term(&self, ease: Ease, length: f64) -> f64 {
        if self.speed == 0.0 {
            return 0.0;
        }
        self.speed
            .mul_add(length, -(self.goal - self.from) * ease.easing.slope_at(0.0))
    }

    fn time_to_rest(&self, rests_within: f64) -> Duration {
        let rests_within = rests_within.max(LEAST_RESTS_WITHIN);
        let away = (self.from - self.goal).abs();
        if away <= rests_within && self.speed.abs() <= rests_within {
            return Duration::ZERO;
        }
        let (bound, rate) = match self.motion {
            Motion::Eased(ease) => return Duration::from_millis(u64::from(ease.millis)),
            Motion::Spring(times) => {
                spring_bound_and_rate(self.from - self.goal, self.speed, times)
            }
            Motion::Coast(times) => {
                let constant = times.time_constant_seconds();
                (away * (1.0 / constant).max(1.0), 1.0 / constant)
            }
        };
        let seconds = (bound / rests_within).ln() / rate;
        if seconds.is_nan() {
            return Duration::ZERO;
        }
        Duration::from_secs_f64((seconds.clamp(0.0, LONGEST_MOVE_SECONDS) * 1000.0).ceil() / 1000.0)
    }
}
