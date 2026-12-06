use host_contract::HostTime;

/// How a [`SpringValue`] moves: how long one swing of its spring would take undamped, and how damped it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpringTimes {
    /// How long one swing takes undamped, in milliseconds: 2π over the square root of its stiffness.
    pub response_millis: u16,
    /// How damped it is, in hundredths of the damping that would just stop it overshooting, below 100.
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

    fn motion(&self, time: HostTime, times: SpringTimes) -> (f64, f64) {
        let seconds = time.0.saturating_sub(self.changed_at.0).as_secs_f64();
        spring_motion(self.start - self.goal, self.start_speed, seconds, times)
    }
}

/// How far from its goal, and how fast, a spring is `seconds` after it was `away` from its goal at `speed`: worked out
/// in closed form for a damped spring of mass 1 below critical damping.
pub fn spring_motion(away: f64, speed: f64, seconds: f64, times: SpringTimes) -> (f64, f64) {
    if seconds <= 0.0 {
        return (away, speed);
    }
    let (decay, swing) = spring_decay_and_swing(times);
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

/// How fast a spring's swings shrink, a second, and how fast it swings, in radians a second.
pub fn spring_decay_and_swing(times: SpringTimes) -> (f64, f64) {
    let natural = spring_natural_speed(times);
    let damping = f64::from(times.damping_percent) / 100.0;
    (
        damping * natural,
        natural * damping.mul_add(-damping, 1.0).sqrt(),
    )
}

/// How fast the spring would swing undamped, in radians a second.
pub fn spring_natural_speed(times: SpringTimes) -> f64 {
    std::f64::consts::TAU / (f64::from(times.response_millis) / 1000.0)
}
