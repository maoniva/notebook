use geometry::Point;
use host_contract::{HostTime, PointerId};

const PAN_STARTS_AFTER: f32 = 12.0;

/// The finger on the strip: where it went down, whether it may still become a pan, and the pan once it is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripTouch {
    pub pointer: PointerId,
    down_at: Point,
    may_pan: bool,
    pub pan: Option<StripPan>,
}

/// A pan under way: where the finger and the strip were as it started, how far the strip may go, and the finger's
/// last two places, for its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripPan {
    finger_from: f32,
    offset_from: f64,
    pub reach: Reach,
    last: FingerSample,
    before: Option<FingerSample>,
    pub against_an_end: bool,
}

/// The least and the most offset a pan may take the strip to.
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

impl StripTouch {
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

impl StripPan {
    pub const fn new(finger_from: f32, offset_from: f64, reach: Reach, time: HostTime) -> Self {
        Self {
            finger_from,
            offset_from,
            reach,
            last: FingerSample {
                x: finger_from,
                time,
            },
            before: None,
            against_an_end: false,
        }
    }

    /// The strip's offset with the finger at `x`, kept within the pan's reach.
    pub fn follow(&mut self, x: f32, time: HostTime) -> f64 {
        let sample = FingerSample { x, time };
        if time == self.last.time {
            self.last = sample;
        } else {
            self.before = Some(std::mem::replace(&mut self.last, sample));
        }
        let wanted = self.offset_from + f64::from(x - self.finger_from);
        self.against_an_end = wanted < self.reach.least || wanted > self.reach.most;
        wanted.clamp(self.reach.least, self.reach.most)
    }

    /// How fast the finger moved sideways between its last two places, in pixels a second, to the right when
    /// positive.
    pub fn speed(&self) -> f64 {
        self.before.map_or(0.0, |before| {
            let seconds = self.last.time.0.saturating_sub(before.time.0).as_secs_f64();
            f64::from(self.last.x - before.x) / seconds
        })
    }
}
