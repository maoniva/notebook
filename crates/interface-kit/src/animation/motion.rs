use std::time::Duration;

use host_contract::HostTime;

use crate::bar_motion::Spring;
use crate::eased::Ease;
use crate::spring_value::{
    SpringTimes, just_damped_bound_and_rate, just_damped_motion, spring_bound_and_rate,
    spring_motion,
};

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

/// How a settle fades: the frequency, a second, of a spring damped just enough not to overshoot its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SettleTimes {
    /// How fast its motion fades, a second: from `d` away and still, after `t` seconds it is `(d + f·d·t)e^(-f·t)`
    /// away.
    pub frequency: u16,
}

impl SettleTimes {
    fn frequency_from(self, away: f64, speed: f64) -> f64 {
        let own = f64::from(self.frequency);
        if away == 0.0 {
            own
        } else {
            (-speed / away).max(own)
        }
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
    /// On a spring damped just enough not to overshoot, keeping the speed it has, and quickened to that speed when it
    /// heads for its goal faster than the spring would carry it, so that it never passes its goal.
    Settle(SettleTimes),
    /// Eased from rest at a set pace: a move of a whole unit takes the ease's time, and a shorter one the share of it
    /// that its distance is of a unit, so a fade turned back goes back from where it was over its share of the time.
    Paced(Ease),
    /// On a spring that starts still from where the value is, as Core Animation's do, and is cut off at its goal at
    /// the spring's settle time.
    SpringFromRest(Spring),
    /// Over a set time, by an easing, starting still from where the value is whatever speed it had.
    EasedFromRest(Ease),
}

impl Motion {
    const fn keeps_speed(self) -> bool {
        !matches!(
            self,
            Self::Paced(_) | Self::SpringFromRest(_) | Self::EasedFromRest(_)
        )
    }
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
            speed: if goal.motion.keeps_speed() {
                speed
            } else {
                0.0
            },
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
            Motion::Eased(ease) | Motion::EasedFromRest(ease) => self.eased(ease, seconds),
            Motion::Spring(times) => {
                let (away, speed) = spring_motion(away, self.speed, seconds, times);
                (self.goal + away, speed)
            }
            Motion::Coast(times) => {
                let constant = times.time_constant_seconds();
                let left = away * (-seconds / constant).exp();
                (self.goal + left, -left / constant)
            }
            Motion::Settle(times) => {
                let decay = times.frequency_from(away, self.speed);
                let (away, speed) = just_damped_motion(away, self.speed, seconds, decay);
                (self.goal + away, speed)
            }
            Motion::Paced(ease) => self.paced(ease, seconds),
            Motion::SpringFromRest(spring) => {
                let (moved, pace) = spring.share_and_pace_after(seconds);
                (away.mul_add(1.0 - moved, self.goal), -away * pace)
            }
        }
    }

    fn paced_length(&self, ease: Ease) -> f64 {
        f64::from(ease.millis) / 1000.0 * (self.goal - self.from).abs()
    }

    fn paced(&self, ease: Ease, seconds: f64) -> (f64, f64) {
        let length = self.paced_length(ease);
        let distance = self.goal - self.from;
        if length <= 0.0 {
            return (self.goal, 0.0);
        }
        let share = (seconds / length).min(1.0);
        (
            distance.mul_add(ease.easing.at(share), self.from),
            distance * ease.easing.slope_at(share) / length,
        )
    }

    fn eased(&self, ease: Ease, seconds: f64) -> (f64, f64) {
        let length = f64::from(ease.millis) / 1000.0;
        if length <= 0.0 {
            return (self.goal, 0.0);
        }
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
            Motion::Eased(ease) | Motion::EasedFromRest(ease) => {
                return Duration::from_millis(u64::from(ease.millis));
            }
            Motion::Paced(ease) => return Duration::from_secs_f64(self.paced_length(ease)),
            Motion::SpringFromRest(spring) => {
                return Duration::from_millis(u64::from(spring.settle_millis));
            }
            Motion::Spring(times) => {
                spring_bound_and_rate(self.from - self.goal, self.speed, times)
            }
            Motion::Coast(times) => {
                let constant = times.time_constant_seconds();
                (away * (1.0 / constant).max(1.0), 1.0 / constant)
            }
            Motion::Settle(times) => {
                let away = self.from - self.goal;
                just_damped_bound_and_rate(away, self.speed, times.frequency_from(away, self.speed))
            }
        };
        let seconds = (bound / rests_within).ln() / rate;
        if seconds.is_nan() {
            return Duration::ZERO;
        }
        let at_the_latest = Duration::from_secs_f64(
            (seconds.clamp(0.0, LONGEST_MOVE_SECONDS) * 1000.0).ceil() / 1000.0,
        );
        match self.motion {
            Motion::Settle(_) => self.first_millisecond_at_rest(at_the_latest, rests_within),
            Motion::Eased(_)
            | Motion::Spring(_)
            | Motion::Coast(_)
            | Motion::Paced(_)
            | Motion::SpringFromRest(_)
            | Motion::EasedFromRest(_) => at_the_latest,
        }
    }

    fn first_millisecond_at_rest(&self, at_the_latest: Duration, rests_within: f64) -> Duration {
        let at_rest = |millis: u64| {
            let (away, speed) = self.place_and_speed_after(Duration::from_millis(millis));
            (away - self.goal).abs() <= rests_within && speed.abs() <= rests_within
        };
        let mut millis = u64::try_from(at_the_latest.as_millis()).unwrap_or(u64::MAX);
        while millis > 0 && at_rest(millis - 1) {
            millis -= 1;
        }
        Duration::from_millis(millis)
    }

    fn place_and_speed_after(&self, after: Duration) -> (f64, f64) {
        let resting = Self {
            rests_at: HostTime(self.started_at.0 + after + Duration::from_millis(1)),
            ..*self
        };
        resting.place_and_speed(HostTime(self.started_at.0 + after))
    }
}
