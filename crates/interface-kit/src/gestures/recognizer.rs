use geometry::Point;
use host_contract::{HostTime, PointerKind, ScrollAxis};

use crate::gesture_values::GestureValuesInEffect;
use crate::second_press::PointerAt;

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

/// What a touch just did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    /// It went down.
    WentDown,
    /// It moved.
    Moved,
    /// It did nothing, and time passed.
    TimePassed,
    /// It lifted.
    Lifted,
}

/// Another finger that is down beside a touch's own, for a recognizer that
/// [waits for one](Recognizer::waits_for_a_second_finger).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondFinger {
    /// Where the touch's own finger was as the later of the two went down.
    pub own_was_at: Point,
    /// Where the other was then.
    pub was_at: Point,
    /// Where the other is now.
    pub now_at: Point,
}

/// A touch of one finger or the mouse, as a [`Recognizer`] is given it. Its points are in the app area.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// What touches.
    pub kind: PointerKind,
    /// What it just did.
    pub phase: TouchPhase,
    /// When and where it went down.
    pub went_down: PointerAt,
    /// The time, and where it is.
    pub now: PointerAt,
    /// Whether the touch before it was a tap on the recognizer's view, near and soon enough.
    pub follows_a_tap: bool,
    /// The other finger, for a recognizer that waits for one, while the same gesture may take both.
    pub second_finger: Option<SecondFinger>,
    /// The distances and times by which gestures are told apart.
    pub values: GestureValuesInEffect,
}

impl Touch {
    fn has_gone(&self) -> f32 {
        self.went_down.point.distance_to(self.now.point)
    }

    pub(crate) fn may_be_a_tap(&self) -> bool {
        self.has_gone() < self.values.drag_distance && !self.has_lasted_a_hold()
    }

    pub(crate) fn has_gone_the_drag_distance(&self) -> bool {
        self.has_gone() >= self.values.drag_distance
    }

    fn may_hold(&self) -> bool {
        self.kind != PointerKind::Mouse
    }

    fn has_lasted_a_hold(&self) -> bool {
        self.may_hold() && self.now.time.0 >= self.went_down.time.0 + self.values.hold_time
    }
}

/// What a recognizer makes of a touch so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognizerAnswer {
    /// The touch may yet be its gesture.
    StillDeciding,
    /// Its gesture claim: the touch is its gesture.
    Mine,
    /// It hears no more of the touch.
    NotMine,
}

/// What watches one touch for one gesture.
///
/// It is asked as the touch goes down, moves and lifts and as time passes, until it says the touch is or is not its
/// gesture or another wins. One declared to run together with the winner is asked on.
///
/// The kit's own gestures are recognizers, and a view brings one of its own with
/// [`Gesture::recognized_by`](crate::Gesture::recognized_by). `docs/design/gestures.md` says how to write one.
pub trait Recognizer {
    /// What it makes of the touch, which just did what its phase says.
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer;

    /// When it wants to be asked again though the touch does nothing.
    fn asks_again_at(
        &self,
        _went_down: HostTime,
        _values: &GestureValuesInEffect,
    ) -> Option<HostTime> {
        None
    }

    /// Whether its gesture takes two fingers. Each has a touch, and the recognizer of each is given the other as
    /// [`Touch::second_finger`]. The first of them to claim its touch wins both. Until then a scroller waits for it only
    /// while its finger has not gone the drag distance.
    fn waits_for_a_second_finger(&self) -> bool {
        false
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
        if !touch.may_hold() || touch.has_gone() >= touch.values.hold_movement {
            RecognizerAnswer::NotMine
        } else if touch.has_lasted_a_hold() {
            RecognizerAnswer::Mine
        } else {
            RecognizerAnswer::StillDeciding
        }
    }

    fn asks_again_at(
        &self,
        went_down: HostTime,
        values: &GestureValuesInEffect,
    ) -> Option<HostTime> {
        Some(HostTime(went_down.0 + values.hold_time))
    }
}

pub struct EverythingRecognizer;

impl Recognizer for EverythingRecognizer {
    fn answer(&mut self, _touch: &Touch) -> RecognizerAnswer {
        RecognizerAnswer::Mine
    }
}

pub struct PinchRecognizer;

impl Recognizer for PinchRecognizer {
    fn answer(&mut self, touch: &Touch) -> RecognizerAnswer {
        let went_apart = touch.second_finger.map_or(0.0, |other| {
            let before = other.own_was_at.distance_to(other.was_at);
            (touch.now.point.distance_to(other.now_at) - before).abs()
        });
        if touch.phase == TouchPhase::Lifted {
            RecognizerAnswer::NotMine
        } else if went_apart >= touch.values.drag_distance {
            RecognizerAnswer::Mine
        } else {
            RecognizerAnswer::StillDeciding
        }
    }

    fn waits_for_a_second_finger(&self) -> bool {
        true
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
