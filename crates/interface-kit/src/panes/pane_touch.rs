use std::collections::VecDeque;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerEvent, PointerId};

use super::PanesPlace;
use crate::kit_scroller::FINGER_DRAG_DISTANCE;

const PAN_STARTS_AFTER: f32 = 12.0;
const SPEED_MEASURED_OVER: Duration = Duration::from_millis(54);

/// The finger on the panes: where it went down, whether it may still become a pan, and the pan once it is one.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneTouch {
    pub pointer: PointerId,
    down_at: Point,
    may_pan: bool,
    pub pan: Option<PanesPan>,
}

/// A pan under way: where the finger and the panes were as it started, how far they may go, and the finger's
/// places over the last 54 ms, or its last two, for its speed.
#[derive(Clone, Debug, PartialEq)]
pub struct PanesPan {
    finger_from: f32,
    pub shift_from: f64,
    pub reach: Reach,
    finger_samples: VecDeque<FingerSample>,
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

impl PanesPlace {
    pub(crate) fn finger_leans_into_pan(self, finger: &PointerEvent) -> bool {
        self.touch_of(finger.pointer).is_some_and(|touch| {
            let across = (finger.position.x - touch.down_at.x).abs();
            let along = (finger.position.y - touch.down_at.y).abs();
            touch.may_pan && across >= FINGER_DRAG_DISTANCE && across > along
        })
    }
}

impl PanesPan {
    pub fn new(finger_from: f32, shift_from: f64, reach: Reach, done_at: HostTime) -> Self {
        Self {
            finger_from,
            shift_from,
            reach,
            finger_samples: VecDeque::from([FingerSample {
                x: finger_from,
                time: done_at,
            }]),
            against_an_end: false,
        }
    }

    /// The panes' shift with the finger at `x`, kept within the pan's reach.
    pub fn follow(&mut self, x: f32, done_at: HostTime) -> f64 {
        let sample = FingerSample { x, time: done_at };
        if self
            .finger_samples
            .back()
            .is_some_and(|last| last.time == done_at)
        {
            self.finger_samples.pop_back();
        }
        self.finger_samples.push_back(sample);
        let window_start = done_at.0.saturating_sub(SPEED_MEASURED_OVER);
        while self.finger_samples.len() > 2
            && self
                .finger_samples
                .front()
                .is_some_and(|first| first.time.0 < window_start)
        {
            self.finger_samples.pop_front();
        }
        let wanted = self.wanted_shift(x);
        self.against_an_end = wanted < self.reach.least || wanted > self.reach.most;
        self.shift_at(x)
    }

    fn wanted_shift(&self, x: f32) -> f64 {
        self.shift_from + f64::from(x - self.finger_from)
    }

    fn shift_at(&self, x: f32) -> f64 {
        self.wanted_shift(x)
            .clamp(self.reach.least, self.reach.most)
    }

    /// The panes' shift as the finger lifts at `x` and `done_at`. A lift where the finger's last move left it adds no
    /// place, so that it keeps the finger's speed.
    pub fn lift(&mut self, x: f32, done_at: HostTime) -> f64 {
        let still = self
            .finger_samples
            .back()
            .is_some_and(|last| last.x.total_cmp(&x).is_eq());
        if still {
            return self.shift_at(x);
        }
        self.follow(x, done_at)
    }

    /// How fast the finger moved sideways as it lifted at `done_at`, in pixels a second, to the right when positive:
    /// over its places in the last 54 ms, or its last two places when it had fewer, and at rest if it last moved
    /// longer before. 54 lies between whole steps of a touch screen read 60 or 120 times a second, so the same swipe is
    /// always measured over as many steps, and as resting or not.
    pub fn windowed_speed_at_lift(&self, done_at: HostTime) -> f64 {
        let (Some(first), Some(last)) = (self.finger_samples.front(), self.finger_samples.back())
        else {
            return 0.0;
        };
        let seconds = last.time.0.saturating_sub(first.time.0).as_secs_f64();
        let still_for = done_at.0.saturating_sub(last.time.0);
        if seconds <= 0.0 || still_for > SPEED_MEASURED_OVER {
            return 0.0;
        }
        f64::from(last.x - first.x) / seconds
    }
}
