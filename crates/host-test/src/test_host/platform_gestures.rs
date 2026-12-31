use std::time::Duration;

use geometry::{Point, Rect};
use host_contract::{
    App, ContestOfFinger, EventOutcome, HostEventKind, HostTime, PointerEvent, PointerKind,
    PointerPhase, ScrollAxis, ScrollerMotion, ScrollerName,
};

use super::TestHost;

const PAN_BEGINS_AFTER: f32 = 10.0;
const HELD_FOR: Duration = Duration::from_millis(500);

/// A stand-in for a gesture of the platform's, which takes part in a finger's touch beside the app's gestures as
/// `docs/design/gestures.md` says, "The platform's gestures".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlatformGesture {
    /// The pan of each scroller under the finger that [`App::scroller_may_take_finger`] leaves it to, along its axis, from 10 points on. It waits until no gesture of the
    /// app's may still win.
    ScrollerPans,
    /// A hold of half a second in a region, as text selection's or the lift of a held row, which waits for nothing.
    HoldIn(Rect),
    /// A drag sideways in a region from 10 points on, as a native segmented control's, which waits for nothing.
    SidewaysDragIn(Rect),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum GestureOfTouch {
    ScrollerPan(ScrollerName, ScrollAxis),
    Hold,
    SidewaysDrag,
}

impl GestureOfTouch {
    fn name(self) -> String {
        match self {
            Self::ScrollerPan(scroller, _) => format!("platform scroll of {}", scroller.0),
            Self::Hold => "platform hold".to_owned(),
            Self::SidewaysDrag => "platform sideways drag".to_owned(),
        }
    }
}

/// How the platform's stand-ins came out of the last touch, each by its name, as `platform hold`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlatformGesturesOfTouch {
    /// The one that began, and so has the finger.
    pub begun: Option<String>,
    /// Those that could still begin when another gesture won, the platform's or the app's.
    pub cancelled: Vec<String>,
    /// Those that may still begin.
    pub waiting: Vec<String>,
}

#[derive(Debug)]
struct PlatformTouch {
    last_event: PointerEvent,
    went_down_at: Point,
    went_down: HostTime,
    waiting: Vec<GestureOfTouch>,
    begun: Option<GestureOfTouch>,
    scroller_offset_before: f64,
    cancelled: Vec<GestureOfTouch>,
}

#[derive(Debug, Default)]
pub(super) struct PlatformGestures {
    taking_part: Vec<PlatformGesture>,
    touch: Option<PlatformTouch>,
    is_down: bool,
}

impl<A: App> TestHost<A> {
    /// Has a stand-in for a gesture of the platform's take part in each touch of a finger from here on, but for one that goes
    /// down while another finger is down. Without one, each finger's events go to the app as they are sent.
    pub fn let_platform_gesture_take_part(&mut self, gesture: PlatformGesture) {
        self.platform_gestures.taking_part.push(gesture);
    }

    /// How the platform's stand-ins came out of the last touch, or stand in it.
    pub fn platform_gestures_of_last_touch(&self) -> PlatformGesturesOfTouch {
        let Some(touch) = &self.platform_gestures.touch else {
            return PlatformGesturesOfTouch::default();
        };
        let names = |gestures: &[GestureOfTouch]| gestures.iter().map(|one| one.name()).collect();
        PlatformGesturesOfTouch {
            begun: touch.begun.map(GestureOfTouch::name),
            cancelled: names(&touch.cancelled),
            waiting: names(&touch.waiting),
        }
    }

    pub(super) fn deliver_pointer_beside_platform_gestures(
        &mut self,
        pointer: PointerEvent,
    ) -> EventOutcome {
        if pointer.kind != PointerKind::Finger || self.platform_gestures.taking_part.is_empty() {
            return self.deliver(HostEventKind::Pointer(pointer));
        }
        if pointer.phase == PointerPhase::Down && !self.platform_gestures.is_down {
            self.platform_gestures.touch = Some(self.platform_touch_at(pointer));
            self.platform_gestures.is_down = true;
        }
        let Some(touch) = (self.platform_gestures.touch.as_mut())
            .filter(|touch| touch.last_event.pointer == pointer.pointer)
        else {
            return self.deliver(HostEventKind::Pointer(pointer));
        };
        touch.last_event = pointer;
        let ends = matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel);
        self.platform_gestures.is_down = !ends;
        if touch.begun.is_some() {
            self.follow_begun_platform_gesture(ends);
            return EventOutcome::Handled;
        }
        let outcome = self.deliver(HostEventKind::Pointer(pointer));
        self.cancel_platform_gestures_the_app_beat();
        if ends {
            self.forget_waiting_platform_gestures();
        } else {
            self.begin_platform_gesture_by_moving();
        }
        outcome
    }

    pub(super) fn platform_hold_begins_at(&self) -> Option<HostTime> {
        let touch = (self.platform_gestures.touch.as_ref())?;
        touch
            .waiting
            .contains(&GestureOfTouch::Hold)
            .then(|| HostTime(touch.went_down.0 + HELD_FOR))
    }

    pub(super) fn begin_platform_hold(&mut self) {
        self.cancel_platform_gestures_the_app_beat();
        if self.platform_hold_begins_at().is_some() {
            self.begin_platform_gesture(GestureOfTouch::Hold);
        }
    }

    pub(super) fn cancel_platform_gestures_the_app_beat(&mut self) {
        if let Some(touch) = &mut self.platform_gestures.touch
            && self.app.contest_of_finger(touch.last_event.pointer) == ContestOfFinger::Won
        {
            touch.cancelled.append(&mut touch.waiting);
        }
    }

    fn forget_waiting_platform_gestures(&mut self) {
        if let Some(touch) = &mut self.platform_gestures.touch {
            touch.waiting.clear();
        }
    }

    fn platform_touch_at(&self, pointer: PointerEvent) -> PlatformTouch {
        let at = pointer.position;
        let mut waiting = Vec::new();
        for gesture in &self.platform_gestures.taking_part {
            match gesture {
                PlatformGesture::ScrollerPans => waiting.extend(
                    (self.scrollers.iter().rev())
                        .filter(|scroller| scroller.region.contains(at))
                        .filter(|scroller| self.app.scroller_may_take_finger(at, scroller.name))
                        .map(|scroller| GestureOfTouch::ScrollerPan(scroller.name, scroller.axis)),
                ),
                PlatformGesture::HoldIn(region) if region.contains(at) => {
                    waiting.push(GestureOfTouch::Hold);
                }
                PlatformGesture::SidewaysDragIn(region) if region.contains(at) => {
                    waiting.push(GestureOfTouch::SidewaysDrag);
                }
                PlatformGesture::HoldIn(_) | PlatformGesture::SidewaysDragIn(_) => {}
            }
        }
        PlatformTouch {
            last_event: pointer,
            went_down_at: at,
            went_down: self.time,
            waiting,
            begun: None,
            scroller_offset_before: 0.0,
            cancelled: Vec::new(),
        }
    }

    fn begin_platform_gesture_by_moving(&mut self) {
        let Some(touch) = &mut self.platform_gestures.touch else {
            return;
        };
        let right = touch.last_event.position.x - touch.went_down_at.x;
        let down = touch.last_event.position.y - touch.went_down_at.y;
        if right.abs().max(down.abs()) < PAN_BEGINS_AFTER {
            return;
        }
        let goes_sideways = right.abs() > down.abs();
        let goes_its_way = |gesture: &GestureOfTouch| match gesture {
            GestureOfTouch::Hold => false,
            GestureOfTouch::SidewaysDrag => goes_sideways,
            GestureOfTouch::ScrollerPan(_, axis) => {
                goes_sideways == (*axis == ScrollAxis::Horizontal)
            }
        };
        let app_decides =
            self.app.contest_of_finger(touch.last_event.pointer) == ContestOfFinger::Undecided;
        let begins = (touch.waiting.iter().copied()).find(|gesture| {
            goes_its_way(gesture)
                && (!app_decides || !matches!(gesture, GestureOfTouch::ScrollerPan(..)))
        });
        match begins {
            Some(gesture) => self.begin_platform_gesture(gesture),
            None => touch.waiting.retain(goes_its_way),
        }
    }

    fn begin_platform_gesture(&mut self, gesture: GestureOfTouch) {
        let offset_before = match gesture {
            GestureOfTouch::ScrollerPan(name, _) => self
                .scroller(name)
                .map_or(0.0, |scroller| scroller.scroller_offset),
            GestureOfTouch::Hold | GestureOfTouch::SidewaysDrag => 0.0,
        };
        let Some(touch) = &mut self.platform_gestures.touch else {
            return;
        };
        touch.begun = Some(gesture);
        touch.scroller_offset_before = offset_before;
        touch.waiting.retain(|waiting| *waiting != gesture);
        touch.cancelled.append(&mut touch.waiting);
        let taken_away = PointerEvent {
            phase: PointerPhase::Cancel,
            button: None,
            ..touch.last_event
        };
        self.deliver(HostEventKind::Pointer(taken_away));
        self.follow_begun_platform_gesture(false);
    }

    fn follow_begun_platform_gesture(&mut self, ends: bool) {
        let Some(PlatformTouch {
            last_event,
            went_down_at,
            begun: Some(GestureOfTouch::ScrollerPan(name, axis)),
            scroller_offset_before,
            ..
        }) = &self.platform_gestures.touch
        else {
            return;
        };
        let (name, before) = (*name, *scroller_offset_before);
        let Some(scroller) = self.scroller(name) else {
            return;
        };
        let (moved, length) = match axis {
            ScrollAxis::Vertical => (
                last_event.position.y - went_down_at.y,
                scroller.region.size.height,
            ),
            ScrollAxis::Horizontal => (
                last_event.position.x - went_down_at.x,
                scroller.region.size.width,
            ),
        };
        let farthest = (scroller.extent - f64::from(length)).max(0.0);
        let motion = if ends {
            ScrollerMotion::Settled
        } else {
            ScrollerMotion::Dragging
        };
        self.move_scroller(
            name,
            (before - f64::from(moved)).clamp(0.0, farthest),
            motion,
        );
    }
}
