use host_contract::HostTime;

/// How a [`SpringValue`] moves: how long one swing of its spring would take undamped, and how damped it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpringTimes {
    /// How long one swing takes undamped, in milliseconds: 2π over the square root of its stiffness.
    pub response_millis: u16,
    /// How damped it is, in hundredths of the damping that would just stop it overshooting: below 100 it swings past
    /// its goal, and above it creeps there.
    pub damping_percent: u8,
}

/// A number that follows a goal on a damped spring of mass 1, and keeps the speed it has when the goal changes.
///
/// It is worked out in closed form from the time of its last change, so the same times give the same value and no
/// step size matters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringValue {
    start: f64,
    start_speed: f64,
    goal: f64,
    changed_at: HostTime,
}

impl SpringValue {
    /// A value still at `value`, with `value` as its goal.
    #[must_use]
    pub const fn at_rest(value: f64) -> Self {
        Self {
            start: value,
            start_speed: 0.0,
            goal: value,
            changed_at: HostTime(std::time::Duration::ZERO),
        }
    }

    /// The goal it heads for.
    #[must_use]
    pub const fn goal(&self) -> f64 {
        self.goal
    }

    /// Heads for `goal` from where it is at `time`, at the speed it has then.
    pub fn head_for(&mut self, goal: f64, time: HostTime, times: SpringTimes) {
        self.start = self.value(time, times);
        self.start_speed = self.speed(time, times);
        self.goal = goal;
        self.changed_at = time;
    }

    /// Puts it at `value`, still, with `value` as its goal.
    pub const fn jump_to(&mut self, value: f64, time: HostTime) {
        self.start = value;
        self.start_speed = 0.0;
        self.goal = value;
        self.changed_at = time;
    }

    /// Where it is at `time`.
    #[must_use]
    pub fn value(&self, time: HostTime, times: SpringTimes) -> f64 {
        self.goal + self.motion(time, times).0
    }

    /// How fast it moves at `time`, a second.
    #[must_use]
    pub fn speed(&self, time: HostTime, times: SpringTimes) -> f64 {
        self.motion(time, times).1
    }

    /// Whether it is within `distance` of its goal at `time`, and slower than `distance` a second.
    #[must_use]
    pub fn is_still(&self, time: HostTime, times: SpringTimes, distance: f64) -> bool {
        let (away, speed) = self.motion(time, times);
        away.abs() <= distance && speed.abs() <= distance
    }

    #[must_use]
    pub(crate) fn settled_value(&self, time: HostTime, times: SpringTimes, distance: f64) -> f64 {
        let (away, speed) = self.motion(time, times);
        if away.abs() <= distance && speed.abs() <= distance {
            self.goal
        } else {
            self.goal + away
        }
    }

    fn motion(&self, time: HostTime, times: SpringTimes) -> (f64, f64) {
        let seconds = time.0.saturating_sub(self.changed_at.0).as_secs_f64();
        spring_motion(self.start - self.goal, self.start_speed, seconds, times)
    }
}

/// How far from its goal, and how fast, a spring is `seconds` after it was `away` from its goal at `speed`: worked out
/// in closed form for a damped spring of mass 1, below, at or above the damping that just stops it overshooting.
pub fn spring_motion(away: f64, speed: f64, seconds: f64, times: SpringTimes) -> (f64, f64) {
    let rests_at_its_goal = away == 0.0 && speed == 0.0;
    if seconds <= 0.0 || rests_at_its_goal {
        return (away, speed);
    }
    match spring_kind(times) {
        SpringKind::Swinging { decay, swing } => {
            let sine_part = decay.mul_add(away, speed) / swing;
            let fading = (-decay * seconds).exp();
            let (sine, cosine) = (swing * seconds).sin_cos();
            let now_away = fading * away.mul_add(cosine, sine_part * sine);
            let now_speed = decay.mul_add(
                -now_away,
                fading * (swing * sine_part).mul_add(cosine, -(swing * away) * sine),
            );
            (now_away, now_speed)
        }
        SpringKind::JustDamped { decay } => just_damped_motion(away, speed, seconds, decay),
        SpringKind::Creeping { slow, fast } => {
            let (slow_part, fast_part) = creeping_parts(away, speed, slow, fast);
            let slow_now = slow_part * (-slow * seconds).exp();
            let fast_now = fast_part * (-fast * seconds).exp();
            (
                slow_now + fast_now,
                -slow.mul_add(slow_now, fast * fast_now),
            )
        }
    }
}

/// How far a spring `away` from its goal at `speed` can be from it, or how fast it can move, at most, and how fast
/// that bound shrinks, a second: the spring is within the bound times e to the minus the rate times the seconds.
pub fn spring_bound_and_rate(away: f64, speed: f64, times: SpringTimes) -> (f64, f64) {
    let natural = spring_natural_speed(times);
    match spring_kind(times) {
        SpringKind::Swinging { decay, swing } => (
            away.hypot(decay.mul_add(away, speed) / swing) * natural.max(1.0),
            decay,
        ),
        SpringKind::JustDamped { decay } => just_damped_bound_and_rate(away, speed, decay),
        SpringKind::Creeping { slow, fast } => {
            let (slow_part, fast_part) = creeping_parts(away, speed, slow, fast);
            let away_bound = slow_part.abs() + fast_part.abs();
            let speed_bound = (slow * slow_part).abs() + (fast * fast_part).abs();
            (away_bound.max(speed_bound), slow)
        }
    }
}

/// How far from its goal, and how fast, a spring damped just enough not to overshoot, whose motion fades by `decay` a
/// second, is `seconds` after it was `away` from its goal at `speed`.
pub fn just_damped_motion(away: f64, speed: f64, seconds: f64, decay: f64) -> (f64, f64) {
    let growing = decay.mul_add(away, speed);
    let fading = (-decay * seconds).exp();
    let now_away = fading * growing.mul_add(seconds, away);
    (now_away, fading.mul_add(growing, -decay * now_away))
}

/// The bound and its rate, as [`spring_bound_and_rate`] gives them, of a spring damped just enough not to overshoot,
/// whose motion fades by `decay` a second.
pub fn just_damped_bound_and_rate(away: f64, speed: f64, decay: f64) -> (f64, f64) {
    let growing = decay.mul_add(away, speed);
    let most_of_seconds_times_fading = 2.0 / (std::f64::consts::E * decay);
    let away_bound = growing
        .abs()
        .mul_add(most_of_seconds_times_fading, away.abs());
    let speed_bound = (decay * growing).abs().mul_add(
        most_of_seconds_times_fading,
        decay.mul_add(-away, growing).abs(),
    );
    (away_bound.max(speed_bound), decay / 2.0)
}

enum SpringKind {
    Swinging { decay: f64, swing: f64 },
    JustDamped { decay: f64 },
    Creeping { slow: f64, fast: f64 },
}

fn spring_kind(times: SpringTimes) -> SpringKind {
    let natural = spring_natural_speed(times);
    let damping = f64::from(times.damping_percent) / 100.0;
    match times.damping_percent {
        0..=99 => SpringKind::Swinging {
            decay: damping * natural,
            swing: natural * damping.mul_add(-damping, 1.0).sqrt(),
        },
        100 => SpringKind::JustDamped { decay: natural },
        _ => {
            let spread = natural * damping.mul_add(damping, -1.0).sqrt();
            SpringKind::Creeping {
                slow: damping.mul_add(natural, -spread),
                fast: damping.mul_add(natural, spread),
            }
        }
    }
}

fn creeping_parts(away: f64, speed: f64, slow: f64, fast: f64) -> (f64, f64) {
    let slow_part = fast.mul_add(away, speed) / (fast - slow);
    (slow_part, away - slow_part)
}

fn spring_natural_speed(times: SpringTimes) -> f64 {
    std::f64::consts::TAU / (f64::from(times.response_millis) / 1000.0)
}
