use std::collections::VecDeque;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId};

use crate::scroll_view::momentum::FINGERS_STILL_BEFORE_LIFT;

const PAN_STARTS_AFTER: f32 = 12.0;
const SPEED_MEASURED_OVER: Duration = Duration::from_millis(50);

/// The finger on the panes: where it went down, whether it may still become a pan, and the pan once it is one.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneTouch {
    pub pointer: PointerId,
    down_at: Point,
    may_pan: bool,
    pub pan: Option<PanesPan>,
}

/// A pan under way: where the finger and the panes were as it started, how far they may go, and the finger's
/// places over the last 50 ms and the one before them, for its speed.
#[derive(Clone, Debug, PartialEq)]
pub struct PanesPan {
    finger_from: f32,
    shift_from: f64,
    pub reach: Reach,
    recent: VecDeque<FingerSample>,
    pub against_an_end: bool,
}

/// The least and the most shift a pan may take the panes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub least: f64,
    pub most: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FingerSample {
    x: f32,
    time: HostTime,
}

impl PaneTouch {
    pub const fn new(pointer: PointerId, down_at: Point, may_pan: bool) -> Self {
        Self {
            pointer,
            down_at,
            may_pan,
            pan: None,
        }
    }

    /// Whether the finger at `position` starts a pan: once it has gone 12 from where it went down, further sideways
    /// than up or down. It is decided once, so a touch that went up or down first never pans.
    pub fn starts_pan(&mut self, position: Point) -> bool {
        if !self.may_pan || self.pan.is_some() {
            return false;
        }
        let travel =
            geometry::Vector::new(position.x - self.down_at.x, position.y - self.down_at.y);
        if travel.x.hypot(travel.y) < PAN_STARTS_AFTER {
            return false;
        }
        self.may_pan = false;
        travel.x.abs() > travel.y.abs()
    }
}

impl PanesPan {
    pub fn new(finger_from: f32, shift_from: f64, reach: Reach, time: HostTime) -> Self {
        Self {
            finger_from,
            shift_from,
            reach,
            recent: VecDeque::from([FingerSample {
                x: finger_from,
                time,
            }]),
            against_an_end: false,
        }
    }

    /// The panes' shift with the finger at `x`, kept within the pan's reach.
    pub fn follow(&mut self, x: f32, time: HostTime) -> f64 {
        let sample = FingerSample { x, time };
        if self.recent.back().is_some_and(|last| last.time == time) {
            self.recent.pop_back();
        }
        self.recent.push_back(sample);
        let window_start = time.0.saturating_sub(SPEED_MEASURED_OVER);
        while self
            .recent
            .get(1)
            .is_some_and(|second| second.time.0 <= window_start)
        {
            self.recent.pop_front();
        }
        let wanted = self.shift_from + f64::from(x - self.finger_from);
        self.against_an_end = wanted < self.reach.least || wanted > self.reach.most;
        wanted.clamp(self.reach.least, self.reach.most)
    }

    /// The panes' shift as the finger lifts at `x` and `time`. A lift where the finger's last move left it adds no
    /// place, so that it keeps the finger's speed.
    pub fn lift(&mut self, x: f32, time: HostTime) -> f64 {
        let still = self
            .recent
            .back()
            .is_some_and(|last| last.x.total_cmp(&x).is_eq());
        if still {
            let wanted = self.shift_from + f64::from(x - self.finger_from);
            return wanted.clamp(self.reach.least, self.reach.most);
        }
        self.follow(x, time)
    }

    /// How fast the finger moved sideways as it lifted at `time`, in pixels a second, to the right when positive: over
    /// at least its last 50 ms, or since the pan started, and at rest if it last moved over 50 ms before.
    pub fn speed_at_lift(&self, time: HostTime) -> f64 {
        let (Some(first), Some(last)) = (self.recent.front(), self.recent.back()) else {
            return 0.0;
        };
        let seconds = last.time.0.saturating_sub(first.time.0).as_secs_f64();
        let still_for = time.0.saturating_sub(last.time.0);
        if seconds <= 0.0 || still_for > FINGERS_STILL_BEFORE_LIFT {
            return 0.0;
        }
        f64::from(last.x - first.x) / seconds
    }
}
