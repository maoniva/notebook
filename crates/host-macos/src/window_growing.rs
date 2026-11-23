use std::time::Duration;

use host_contract::WindowGrowthMotion;

const SETTLED_WITHIN_POINTS: f64 = 0.5;

/// A widening of the window along the spring the app asked for.
///
/// It is the left and right edges of the window's frame in points, from where they were when it began to where they
/// are going. The edges are worked out in closed form from the time since it began, so the display's refresh rate makes no
/// difference to where they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowGrowing {
    from: (f64, f64),
    to: (f64, f64),
    motion: WindowGrowthMotion,
}

impl WindowGrowing {
    /// A widening of the frame whose edges are at `edges` by `left` on the left and `right` on the right, moving as
    /// `motion` says.
    #[must_use]
    pub const fn new(edges: (f64, f64), left: f64, right: f64, motion: WindowGrowthMotion) -> Self {
        Self {
            from: edges,
            to: (edges.0 - left, edges.1 + right),
            motion,
        }
    }

    /// The same widening, `elapsed` after it began, widened further by `left` and `right` from where its edges are
    /// then: a second request while one is being made adds to what is left of the first. It begins again then.
    #[must_use]
    pub fn widened(self, elapsed: Duration, left: f64, right: f64) -> Self {
        let edges = self.edges_at(elapsed);
        Self {
            from: edges,
            to: (self.to.0 - left, self.to.1 + right),
            motion: self.motion,
        }
    }

    /// Where the frame's left and right edges are going.
    #[must_use]
    pub const fn goal(&self) -> (f64, f64) {
        self.to
    }

    /// Where the frame's left and right edges are `elapsed` after it began.
    #[must_use]
    pub fn edges_at(&self, elapsed: Duration) -> (f64, f64) {
        if self.is_done_at(elapsed) {
            return self.to;
        }
        let share = self.share_at(elapsed);
        (
            (self.to.0 - self.from.0).mul_add(share, self.from.0),
            (self.to.1 - self.from.1).mul_add(share, self.from.1),
        )
    }

    /// Whether the edges are where they are going `elapsed` after it began, within half a point and moving no more.
    #[must_use]
    pub fn is_done_at(&self, elapsed: Duration) -> bool {
        let longest = (self.to.0 - self.from.0)
            .abs()
            .max((self.to.1 - self.from.1).abs());
        if longest <= SETTLED_WITHIN_POINTS {
            return true;
        }
        let (share, speed) = self.motion_at(elapsed);
        (1.0 - share).abs() * longest <= SETTLED_WITHIN_POINTS
            && speed.abs() * longest <= SETTLED_WITHIN_POINTS
    }

    fn share_at(&self, elapsed: Duration) -> f64 {
        self.motion_at(elapsed).0
    }

    /// How far along its way it is, from 0 to 1 and past it as the spring overshoots, and how fast that share moves
    /// a second, for a spring that starts still.
    fn motion_at(&self, elapsed: Duration) -> (f64, f64) {
        let WindowGrowthMotion::Spring { response, damping } = self.motion else {
            return (1.0, 0.0);
        };
        let seconds = elapsed.as_secs_f64();
        let response = response.as_secs_f64();
        if response <= 0.0 {
            return (1.0, 0.0);
        }
        let damping = f64::from(damping).clamp(0.0, 0.999);
        let natural = std::f64::consts::TAU / response;
        let damped = natural * damping.mul_add(-damping, 1.0).sqrt();
        let decay = (-damping * natural * seconds).exp();
        let sine = (damped * seconds).sin();
        let cosine = (damped * seconds).cos();
        let lean = damping * natural / damped;
        let share = decay.mul_add(-lean.mul_add(sine, cosine), 1.0);
        let speed = decay * sine * (natural * natural / damped);
        (share, speed)
    }
}
