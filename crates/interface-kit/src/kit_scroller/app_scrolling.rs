use geometry::Vector;
use host_contract::{
    HostTime, PointerEvent, PointerKind, PointerPhase, ScrollDelta, ScrollEvent, ScrollPhase,
    ScrollerMotion,
};

use super::axis::AlongAxis;
use super::momentum::{Momentum, SpeedTrack};
use super::{FINGER_DRAG_DISTANCE, FingerDrag, Gesture, KitScroller};

impl KitScroller {
    pub(super) fn take_scroll(&mut self, scroll: &ScrollEvent, time: HostTime) -> bool {
        let line_length = self.place.map_or(0.0, |place| place.line_length);
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) => Vector::new(lines.x * line_length, lines.y * line_length),
            ScrollDelta::Pixels(pixels) => pixels,
        };
        let (along, across) = self.axis.along_and_across(delta);
        match scroll.phase {
            ScrollPhase::Wheel => {
                let mine = self.in_region(scroll.position) && along.abs() > across.abs();
                if mine {
                    self.stop();
                    self.scroll_by(along);
                }
                mine
            }
            ScrollPhase::FingerStart => {
                self.gesture = self
                    .in_region(scroll.position)
                    .then_some(Gesture::Undecided);
                if self.gesture.is_some() {
                    self.momentum = None;
                    self.motion = ScrollerMotion::Settled;
                }
                false
            }
            ScrollPhase::FingerMove => {
                if self.gesture == Some(Gesture::Undecided) && (along != 0.0 || across != 0.0) {
                    let taken = along.abs() > across.abs();
                    self.gesture = Some(if taken {
                        Gesture::Taken
                    } else {
                        Gesture::Declined
                    });
                    if taken {
                        self.speed = Some(SpeedTrack::starting_at(time));
                        self.motion = ScrollerMotion::Dragging;
                    }
                }
                if self.gesture != Some(Gesture::Taken) {
                    return false;
                }
                self.scroll_by(along);
                if let Some(speed) = self.speed.as_mut() {
                    speed.follow(f64::from(along), time);
                }
                true
            }
            ScrollPhase::FingerEnd => {
                let taken = self.gesture.take() == Some(Gesture::Taken);
                if taken {
                    self.let_go(time);
                }
                taken
            }
        }
    }

    pub(super) fn take_finger(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        if pointer.kind != PointerKind::Finger {
            return false;
        }
        let follows_another = self
            .finger
            .is_some_and(|finger| finger.pointer != pointer.pointer);
        if follows_another && pointer.phase != PointerPhase::Down {
            return false;
        }
        let at = self.axis.of_point(pointer.position);
        match pointer.phase {
            PointerPhase::Down => {
                self.finger = self.in_region(pointer.position).then_some(FingerDrag {
                    pointer: pointer.pointer,
                    pressed_at: at,
                    offset_before: self.offset,
                    dragging: false,
                });
                if self.finger.is_some() {
                    self.momentum = None;
                    self.motion = ScrollerMotion::Settled;
                }
                false
            }
            PointerPhase::Move => self.drag_finger(at, time),
            PointerPhase::Up => {
                let dragged = self.finger.take().is_some_and(|finger| finger.dragging);
                if dragged {
                    self.let_go(time);
                }
                dragged
            }
            PointerPhase::Cancel => {
                let dragged = self.finger.take().is_some_and(|finger| finger.dragging);
                self.speed = None;
                self.motion = ScrollerMotion::Settled;
                dragged
            }
            _ => false,
        }
    }

    fn drag_finger(&mut self, at: f32, time: HostTime) -> bool {
        let Some(mut finger) = self.finger else {
            return false;
        };
        let moved = at - finger.pressed_at;
        if !finger.dragging {
            if moved.abs() < FINGER_DRAG_DISTANCE {
                return false;
            }
            finger.dragging = true;
            self.speed = Some(SpeedTrack::starting_at(time));
            self.motion = ScrollerMotion::Dragging;
        }
        let before = self.offset;
        self.offset =
            (finger.offset_before - f64::from(moved.trunc())).clamp(0.0, self.farthest_offset());
        if let Some(speed) = self.speed.as_mut() {
            speed.follow(self.offset - before, time);
        }
        self.finger = Some(finger);
        true
    }

    fn let_go(&mut self, time: HostTime) {
        let speed = self
            .speed
            .take()
            .and_then(|speed| speed.speed_at_lift(time));
        let farthest = self.farthest_offset();
        let toward_an_end = speed.is_some_and(|speed| {
            (speed > 0.0 && self.offset < farthest) || (speed < 0.0 && self.offset > 0.0)
        });
        match speed.filter(|_| toward_an_end) {
            Some(speed) => {
                self.pixels_carried = 0.0;
                self.momentum = Some(Momentum::new(time, self.offset, speed));
                self.motion = ScrollerMotion::Decelerating;
                self.frame_wanted = true;
            }
            None => self.motion = ScrollerMotion::Settled,
        }
    }
}
