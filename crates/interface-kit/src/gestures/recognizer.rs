use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerKind, ScrollAxis};

use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::second_press::{CLICK_DISTANCE, PressAt};

const HOLD_TIME: Duration = Duration::from_millis(500);
const DOUBLE_TAP_DISTANCE: f32 = 45.0;

/// A way a drag goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragDirection {
    /// Up the screen.
    Up,
    /// Down the screen.
    Down,
    /// To the left.
    Left,
    /// To the right.
    Right,
}

/// The distances and times by which gestures are told apart. A mouse has no time for a hold, since it holds nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureValues {
    pub drag_distance: f32,
    pub hold_time: Option<Duration>,
    pub hold_movement: f32,
    pub double_tap_distance: f32,
}

impl GestureValues {
    const FINGER: Self = Self {
        drag_distance: FINGER_DRAG_DISTANCE,
        hold_time: Some(HOLD_TIME),
        hold_movement: FINGER_DRAG_DISTANCE,
        double_tap_distance: DOUBLE_TAP_DISTANCE,
    };
    const MOUSE: Self = Self {
        drag_distance: CLICK_DISTANCE,
        hold_time: None,
        hold_movement: CLICK_DISTANCE,
        double_tap_distance: CLICK_DISTANCE,
    };

    /// The kit's own values for a pointer of `kind`.
    pub const fn of(kind: PointerKind) -> Self {
        match kind {
            PointerKind::Mouse => Self::MOUSE,
            PointerKind::Finger | PointerKind::Pen => Self::FINGER,
        }
    }
}

/// What a touch just did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    WentDown,
    Moved,
    TimePassed,
    Lifted,
}

/// A touch as a recognizer is given it: what it just did, where and when, where and when it went down, and whether the
/// touch before it was a tap on the recognizer's view, near and soon enough.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub kind: PointerKind,
    pub phase: TouchPhase,
    pub went_down: PressAt,
    pub now: PressAt,
    pub follows_a_tap: bool,
    pub values: GestureValues,
}

impl Touch {
    fn has_gone(&self) -> f32 {
        self.went_down.point.distance_to(self.now.point)
    }

    /// Whether it is a tap so far, or one as it lifts.
    pub fn may_be_a_tap(&self) -> bool {
        self.has_gone() < self.values.drag_distance && !self.has_lasted_a_hold()
    }

    fn has_lasted_a_hold(&self) -> bool {
        self.values
            .hold_time
            .is_some_and(|hold| self.now.time.0 >= self.went_down.time.0 + hold)
    }
}

/// What a recognizer makes of a touch so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognizerAnswer {
    StillDeciding,
    /// Its gesture claim: the touch is its gesture.
    Mine,
    /// It hears no more of the touch.
    NotMine,
}

/// What watches one touch for one gesture. It is asked as the touch goes down, moves and lifts and as time passes, until
/// it says the touch is or is not its gesture or another wins.
pub trait Recognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer;

    /// When it wants to be asked again though the touch does nothing.
    fn asks_again_at(&self, _went_down: HostTime, _values: &GestureValues) -> Option<HostTime> {
        None
    }
}

const fn mine_as_it_lifts(phase: TouchPhase) -> RecognizerAnswer {
    match phase {
        TouchPhase::Lifted => RecognizerAnswer::Mine,
        TouchPhase::WentDown | TouchPhase::Moved | TouchPhase::TimePassed => {
            RecognizerAnswer::StillDeciding
        }
    }
}

pub struct TapRecognizer;

impl Recognizer for TapRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        if touch.may_be_a_tap() {
            mine_as_it_lifts(touch.phase)
        } else {
            RecognizerAnswer::NotMine
        }
    }
}

pub struct DoubleTapRecognizer;

impl Recognizer for DoubleTapRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        if !touch.follows_a_tap || !touch.may_be_a_tap() {
            RecognizerAnswer::NotMine
        } else if touch.kind == PointerKind::Mouse {
            RecognizerAnswer::Mine
        } else {
            mine_as_it_lifts(touch.phase)
        }
    }
}

pub struct HoldRecognizer;

impl Recognizer for HoldRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        if touch.values.hold_time.is_none() || touch.has_gone() >= touch.values.hold_movement {
            RecognizerAnswer::NotMine
        } else if touch.has_lasted_a_hold() {
            RecognizerAnswer::Mine
        } else {
            RecognizerAnswer::StillDeciding
        }
    }

    fn asks_again_at(&self, went_down: HostTime, values: &GestureValues) -> Option<HostTime> {
        values.hold_time.map(|hold| HostTime(went_down.0 + hold))
    }
}

pub struct DragRecognizer {
    pub directions: &'static [DragDirection],
}

impl DragRecognizer {
    /// The drag that scrolls a scroller along `axis`.
    pub const fn along(axis: ScrollAxis) -> Self {
        Self {
            directions: match axis {
                ScrollAxis::Vertical => &[DragDirection::Up, DragDirection::Down],
                ScrollAxis::Horizontal => &[DragDirection::Left, DragDirection::Right],
            },
        }
    }
}

fn direction_gone(from: Point, to: Point, distance: f32) -> Option<DragDirection> {
    let (right, down) = (to.x - from.x, to.y - from.y);
    if right.abs().max(down.abs()) < distance {
        return None;
    }
    Some(match (right.abs() > down.abs(), right > 0.0, down > 0.0) {
        (true, true, _) => DragDirection::Right,
        (true, false, _) => DragDirection::Left,
        (false, _, true) => DragDirection::Down,
        (false, _, false) => DragDirection::Up,
    })
}

impl Recognizer for DragRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        match direction_gone(
            touch.went_down.point,
            touch.now.point,
            touch.values.drag_distance,
        ) {
            None => RecognizerAnswer::StillDeciding,
            Some(direction) if self.directions.contains(&direction) => RecognizerAnswer::Mine,
            Some(_) => RecognizerAnswer::NotMine,
        }
    }
}

/// A press of a view that still takes its touches by the kit's older routing, which acts as the touch lifts.
pub struct OlderPressRecognizer;

impl Recognizer for OlderPressRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        mine_as_it_lifts(touch.phase)
    }
}
