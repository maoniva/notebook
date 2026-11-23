use host_contract::HostTime;

const FREQUENCY: f64 = 18.0;
const STILL_WITHIN: f64 = 0.1;
const STILL_BELOW_SPEED: f64 = 2.0;

/// Where the strip sets off from, and how fast, in pixels a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripMotion {
    pub start: f64,
    pub speed: f64,
}

/// Where the strip lies: on a critically damped spring heading for a goal, or held where a finger keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripSpring {
    start: f64,
    start_speed: f64,
    goal: f64,
    frequency: f64,
    changed_at: HostTime,
    held: bool,
}

impl StripSpring {
    pub const fn at_rest(value: f64, time: HostTime) -> Self {
        Self {
            start: value,
            start_speed: 0.0,
            goal: value,
            frequency: FREQUENCY,
            changed_at: time,
            held: false,
        }
    }

    pub const fn goal(&self) -> f64 {
        self.goal
    }

    pub fn value(&self, time: HostTime) -> f64 {
        if self.held || self.settled(time) {
            return if self.held { self.start } else { self.goal };
        }
        self.goal + self.motion(time).0
    }

    pub fn is_still(&self, time: HostTime) -> bool {
        self.held || self.settled(time)
    }

    pub fn head_for(&mut self, goal: f64, time: HostTime) {
        let (start, speed) = if self.held {
            (self.start, 0.0)
        } else {
            (self.value(time), self.speed(time))
        };
        self.set_off(StripMotion { start, speed }, goal, time);
    }

    pub fn set_off(&mut self, motion: StripMotion, goal: f64, time: HostTime) {
        let StripMotion { start, speed } = motion;
        let away = start - goal;
        self.frequency = if away == 0.0 {
            FREQUENCY
        } else {
            (-speed / away).max(FREQUENCY)
        };
        self.start = start;
        self.start_speed = speed;
        self.goal = goal;
        self.changed_at = time;
        self.held = false;
    }

    pub const fn jump_to(&mut self, value: f64, time: HostTime) {
        *self = Self::at_rest(value, time);
    }

    pub const fn hold_at(&mut self, value: f64, time: HostTime) {
        self.start = value;
        self.start_speed = 0.0;
        self.changed_at = time;
        self.held = true;
    }

    pub fn let_go(&mut self, time: HostTime) {
        if self.held {
            let motion = StripMotion {
                start: self.start,
                speed: 0.0,
            };
            self.set_off(motion, self.goal, time);
        }
    }

    fn speed(&self, time: HostTime) -> f64 {
        if self.settled(time) {
            0.0
        } else {
            self.motion(time).1
        }
    }

    fn settled(&self, time: HostTime) -> bool {
        let (away, speed) = self.motion(time);
        away.abs() <= STILL_WITHIN && speed.abs() < STILL_BELOW_SPEED
    }

    fn motion(&self, time: HostTime) -> (f64, f64) {
        let seconds = time.0.saturating_sub(self.changed_at.0).as_secs_f64();
        let away = self.start - self.goal;
        let frequency = self.frequency;
        let growth = frequency.mul_add(away, self.start_speed);
        let decay = (-frequency * seconds).exp();
        (
            growth.mul_add(seconds, away) * decay,
            (frequency * growth).mul_add(-seconds, self.start_speed) * decay,
        )
    }
}
