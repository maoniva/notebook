/// One of the animations by which UIKit moves a view: it starts the view a distance away from where it is laid out, and
/// takes that distance away along the spring of a `CASpringAnimation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringMove {
    /// How far from where it is laid out the view starts, in points.
    pub starts_away: f64,
    /// When it began, in seconds on Core Animation's clock, or `None` while Core Animation has yet to begin it.
    pub began: Option<f64>,
    /// How long it lasts, in seconds.
    pub seconds: f64,
    /// The spring's stiffness over its mass.
    pub stiffness_per_mass: f64,
    /// The spring's damping over its mass.
    pub damping_per_mass: f64,
}

impl SpringMove {
    /// How far from where it is laid out the view is at `time`. A spring damped past the critical moves as the critical
    /// one of its stiffness does, as `CASpringAnimation` has it.
    #[must_use]
    pub fn away_at(&self, time: f64) -> f64 {
        let elapsed = self.began.map_or(0.0, |began| (time - began).max(0.0));
        if elapsed >= self.seconds {
            return 0.0;
        }
        let frequency = self.stiffness_per_mass.sqrt();
        let decay = (self.damping_per_mass / 2.0).min(frequency);
        let ringing = decay
            .mul_add(-decay, self.stiffness_per_mass)
            .max(0.0)
            .sqrt();
        let share_left_undamped = if ringing * elapsed < f64::EPSILON.sqrt() {
            decay.mul_add(elapsed, 1.0)
        } else {
            (decay / ringing).mul_add((ringing * elapsed).sin(), (ringing * elapsed).cos())
        };
        self.starts_away * share_left_undamped * (-decay * elapsed).exp()
    }

    /// The same move with its animation's time running at `speed`, 1 being as fast as the clock.
    #[must_use]
    pub fn at_speed(self, speed: f64) -> Self {
        Self {
            seconds: self.seconds / speed,
            stiffness_per_mass: self.stiffness_per_mass * speed * speed,
            damping_per_mass: self.damping_per_mass * speed,
            ..self
        }
    }
}

/// A refresh of the display as a display link tells of it, in seconds on Core Animation's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refresh {
    /// When it came.
    pub came_at: f64,
    /// How long until the next.
    pub interval: f64,
}

impl Refresh {
    /// When the display shows a frame drawn at `now`, where a frame is shown `shown_after` the refresh it is drawn for.
    ///
    /// More refreshes can have gone by since this one: the frame is then for the last of those.
    #[must_use]
    pub fn frame_shown_at(self, now: f64, shown_after: f64) -> f64 {
        let refreshes_gone_by = ((now - self.came_at) / self.interval).floor().max(0.0);
        refreshes_gone_by.mul_add(self.interval, self.came_at) + shown_after
    }
}
