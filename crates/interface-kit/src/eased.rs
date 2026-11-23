use host_contract::HostTime;

use crate::Easing;

/// How long an [`Eased`] number takes to reach its goal, and how it moves on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ease {
    /// How long it takes, in milliseconds.
    pub millis: u16,
    /// How it moves over that time.
    pub easing: Easing,
}

/// A number that goes from where it is to a goal over a time, by an easing.
///
/// It is worked out from the time it started, so the same times give the same value. Sent on to a new goal while it
/// moves, it goes on from where it is then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eased {
    from: f64,
    to: f64,
    started_at: HostTime,
    ease: Ease,
}

impl Eased {
    /// A number at `value`, still.
    #[must_use]
    pub const fn still(value: f64) -> Self {
        Self {
            from: value,
            to: value,
            started_at: HostTime(std::time::Duration::ZERO),
            ease: Ease {
                millis: 0,
                easing: Easing::Linear,
            },
        }
    }

    /// A number at `value`, still, that goes on to a goal it is sent to as `ease` says.
    #[must_use]
    pub const fn still_easing(value: f64, ease: Ease) -> Self {
        Self {
            from: value,
            to: value,
            started_at: HostTime(std::time::Duration::ZERO),
            ease,
        }
    }

    /// A number going from `from` to `to` from `time`, as `ease` says.
    #[must_use]
    pub const fn start(from: f64, to: f64, time: HostTime, ease: Ease) -> Self {
        Self {
            from,
            to,
            started_at: time,
            ease,
        }
    }

    /// Goes on to `to` from where it is at `time`, over its time again.
    pub fn head_for(&mut self, to: f64, time: HostTime) {
        *self = Self::start(self.value(time), to, time, self.ease);
    }

    /// The goal it goes to.
    #[must_use]
    pub const fn goal(&self) -> f64 {
        self.to
    }

    /// Where it is at `time`: its goal once its time is over.
    #[must_use]
    pub fn value(&self, time: HostTime) -> f64 {
        if self.is_still(time) {
            return self.to;
        }
        let gone = time.0.saturating_sub(self.started_at.0).as_secs_f64() * 1000.0;
        let moved = self.ease.easing.at(gone / f64::from(self.ease.millis));
        (self.to - self.from).mul_add(moved, self.from)
    }

    /// Whether it has reached its goal by `time`.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        if self.from.total_cmp(&self.to).is_eq() {
            return true;
        }
        let gone = time.0.saturating_sub(self.started_at.0);
        gone >= std::time::Duration::from_millis(u64::from(self.ease.millis))
    }
}
