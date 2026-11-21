use geometry::{Point, Rect, Vector};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, PointerEvent, PointerKind, PointerPhase,
    ScrollAxis, ScrollBar, ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion,
    ScrollerMove, ScrollerName, Scrolling,
};

mod momentum;

use momentum::{Momentum, SpeedTrack};

/// How far a finger moves along a scroll view before its touch becomes a drag of the scroll view.
pub const FINGER_DRAG_DISTANCE: f32 = 10.0;

/// One region of the interface that scrolls along one axis, whichever way the host scrolls.
///
/// With [`Scrolling::HostScroller`] it is a scroller of the host's, named and described whole: it sends a
/// `SetScroller` whenever its place, its content or its offset changed, and follows the host's moves of its own
/// scroller, bounce included. With [`Scrolling::AppMomentum`] it sends no scroller and makes the scrolling itself:
/// from a wheel's lines, a trackpad's pixels and a finger's drag that start in its region, with momentum after the
/// fingers lift, stopping at either end. Either way the code above it reads one offset.
///
/// A gesture with [`Scrolling::AppMomentum`] is its own only if it starts in its region and its first move is mostly
/// along its axis; it decides once and keeps or declines the whole gesture and its momentum, and a wheel's turn with
/// no gesture is decided alone. A mouse's drag never scrolls it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollView {
    name: ScrollerName,
    axis: ScrollAxis,
    scroll_bar: ScrollBar,
    scrolling: Option<Scrolling>,
    place: Option<ScrollPlace>,
    offset: f64,
    motion: ScrollerMotion,
    move_asked: Option<ScrollerMove>,
    told: Option<Scroller>,
    gesture: Option<Gesture>,
    speed: Option<SpeedTrack>,
    momentum: Option<Momentum>,
    finger: Option<FingerDrag>,
    frame_wanted: bool,
}

/// Where a scroll view lies, how long its content is, and how far one line of a wheel that clicks moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollPlace {
    /// Where it lies in the app area, and takes the gestures that start there.
    pub region: Rect,
    /// How long its content is along its axis.
    pub content_length: f64,
    /// How far one line of a wheel that clicks moves it, in pixels.
    pub line_length: f32,
}

/// What a scroll view did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrollResponse {
    /// The event was the scroll view's, so nothing under it takes it.
    pub taken: bool,
    /// Its offset moved, so what it scrolls needs drawing again.
    pub moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Undecided,
    Taken,
    Declined,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FingerDrag {
    pressed_at: f32,
    offset_before: f64,
    dragging: bool,
}

impl ScrollView {
    /// A scroll view named `name`, scrolling along `axis`, with the platform's scroll bar when `scroll_bar` is
    /// [`ScrollBar::Shown`] and a host draws one. It takes no input until it is placed.
    #[must_use]
    pub const fn new(name: ScrollerName, axis: ScrollAxis, scroll_bar: ScrollBar) -> Self {
        Self {
            name,
            axis,
            scroll_bar,
            scrolling: None,
            place: None,
            offset: 0.0,
            motion: ScrollerMotion::Settled,
            move_asked: None,
            told: None,
            gesture: None,
            speed: None,
            momentum: None,
            finger: None,
            frame_wanted: false,
        }
    }

    /// Follows a host whose scrolling ability is `scrolling`, as the host's state says: what [`Self::handle_event`]
    /// does with a [`HostEventKind::Started`] or [`HostEventKind::StateChanged`].
    pub const fn set_scrolling(&mut self, scrolling: Scrolling) {
        self.scrolling = Some(scrolling);
    }

    /// Puts it where `place` says, keeping its offset within its ends while nothing moves it. Called again whenever
    /// any of it changes; the next drain tells the host.
    pub fn place(&mut self, place: ScrollPlace) {
        self.place = Some(place);
        if self.motion == ScrollerMotion::Settled {
            let kept = self.offset.clamp(0.0, self.farthest_offset());
            if kept.total_cmp(&self.offset).is_ne() {
                self.offset = kept;
                self.move_asked = Some(ScrollerMove::Jump);
            }
        }
    }

    /// It stops taking input, stops moving, and the host's scroller is removed, until the next [`Self::place`].
    pub const fn hide(&mut self) {
        self.place = None;
        self.stop();
    }

    /// Moves it to `offset`, kept within its ends, applied as `moved` says.
    pub fn move_to(&mut self, offset: f64, moved: ScrollerMove) {
        self.offset = offset.clamp(0.0, self.farthest_offset());
        if moved != ScrollerMove::KeepMotion {
            self.stop();
        }
        self.move_asked = Some(match self.move_asked {
            Some(ScrollerMove::Jump) => ScrollerMove::Jump,
            _ => moved,
        });
    }

    /// Takes the events that are its own: the host's state, which says how the host scrolls; moves of its own
    /// scroller; and, with [`Scrolling::AppMomentum`], scrolling input and a finger's drag that start in its region.
    pub fn handle_event(&mut self, event: &HostEvent) -> ScrollResponse {
        let before = self.offset;
        let taken = match &event.kind {
            HostEventKind::Started(state) | HostEventKind::StateChanged(state) => {
                self.set_scrolling(state.abilities.scrolling);
                false
            }
            HostEventKind::ScrollerMoved {
                scroller,
                scroller_offset,
                motion,
            } if *scroller == self.name && self.told.is_some() => {
                self.offset = *scroller_offset;
                self.motion = *motion;
                if let Some(told) = self.told.as_mut() {
                    told.scroller_offset = *scroller_offset;
                }
                true
            }
            HostEventKind::Scroll(scroll) if self.makes_momentum() => {
                self.take_scroll(scroll, event.time)
            }
            HostEventKind::Pointer(pointer) if self.makes_momentum() => {
                self.take_finger(pointer, event.time)
            }
            _ => false,
        };
        let moved = before.total_cmp(&self.offset).is_ne();
        ScrollResponse { taken, moved }
    }

    /// Moves its own momentum on to `time`, the time of the frame about to be drawn.
    pub fn advance(&mut self, time: HostTime) {
        let Some(momentum) = self.momentum else {
            return;
        };
        let farthest = self.farthest_offset();
        let offset = momentum.offset_at(time);
        self.offset = offset.clamp(0.0, farthest);
        let at_end = if momentum.moves_forward() {
            offset >= farthest
        } else {
            offset <= 0.0
        };
        let stopped = at_end || momentum.has_stopped_at(time);
        if stopped {
            self.momentum = None;
            self.motion = ScrollerMotion::Settled;
        }
        self.frame_wanted = !stopped;
    }

    /// How far its content is moved from its start: past an end while the host's scroller bounces.
    #[must_use]
    pub const fn offset(&self) -> f64 {
        self.offset
    }

    /// Where its content's top left corner is drawn in the app area: the region's corner less the offset.
    #[must_use]
    pub fn content_origin(&self) -> Point {
        let corner = self
            .place
            .map_or(Point::new(0.0, 0.0), |place| place.region.origin);
        let offset = geometry::pixels_from_f64(self.offset);
        match self.axis {
            ScrollAxis::Horizontal => Point::new(corner.x - offset, corner.y),
            ScrollAxis::Vertical => Point::new(corner.x, corner.y - offset),
        }
    }

    /// Whether it is dragged, decelerating, animating or settled, whoever moves it.
    #[must_use]
    pub const fn motion(&self) -> ScrollerMotion {
        self.motion
    }

    /// The requests it has for the host: its scroller, set or removed, with [`Scrolling::HostScroller`], and a
    /// frame while its own momentum moves it. A move by input or by the host's scroller is the user's to draw, as
    /// [`ScrollResponse::moved`] says.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if std::mem::take(&mut self.frame_wanted) {
            requests.push(HostRequest::Frame);
        }
        if self.scrolling != Some(Scrolling::HostScroller) {
            self.move_asked = None;
            return;
        }
        let Some(place) = self.place else {
            if self.told.take().is_some() {
                requests.push(HostRequest::RemoveScroller(self.name));
            }
            self.move_asked = None;
            return;
        };
        let moved = self.move_asked.take();
        let scroller = Scroller {
            name: self.name,
            axis: self.axis,
            region: place.region,
            extent: place.content_length,
            scroller_offset: self.offset,
            scroll_bar: self.scroll_bar,
            moved: moved.unwrap_or_else(|| {
                if self.told.is_some() {
                    ScrollerMove::KeepMotion
                } else {
                    ScrollerMove::Jump
                }
            }),
        };
        let same = self.told.is_some_and(|told| {
            Scroller {
                moved: scroller.moved,
                ..told
            } == scroller
        });
        if same && moved.is_none() {
            return;
        }
        self.told = Some(scroller);
        requests.push(HostRequest::SetScroller(scroller));
    }

    fn makes_momentum(&self) -> bool {
        self.scrolling == Some(Scrolling::AppMomentum) && self.place.is_some()
    }

    fn farthest_offset(&self) -> f64 {
        self.place.map_or(0.0, |place| {
            let length = match self.axis {
                ScrollAxis::Horizontal => place.region.size.width,
                ScrollAxis::Vertical => place.region.size.height,
            };
            (place.content_length - f64::from(length)).max(0.0)
        })
    }

    const fn stop(&mut self) {
        self.gesture = None;
        self.speed = None;
        self.momentum = None;
        self.finger = None;
        self.motion = ScrollerMotion::Settled;
    }

    fn in_region(&self, point: Point) -> bool {
        self.place.is_some_and(|place| place.region.contains(point))
    }

    const fn along(&self, delta: Vector) -> (f32, f32) {
        match self.axis {
            ScrollAxis::Horizontal => (delta.x, delta.y),
            ScrollAxis::Vertical => (delta.y, delta.x),
        }
    }

    fn scroll_by(&mut self, distance: f64) {
        self.offset = (self.offset + distance).clamp(0.0, self.farthest_offset());
    }

    fn take_scroll(&mut self, scroll: &ScrollEvent, time: HostTime) -> bool {
        let line_length = self.place.map_or(0.0, |place| place.line_length);
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) => Vector::new(lines.x * line_length, lines.y * line_length),
            ScrollDelta::Pixels(pixels) => pixels,
        };
        let (along, across) = self.along(delta);
        match scroll.phase {
            ScrollPhase::Wheel => {
                let mine = self.in_region(scroll.position) && along.abs() > across.abs();
                if mine {
                    self.stop();
                    self.scroll_by(f64::from(along));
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
                self.scroll_by(f64::from(along));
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

    fn take_finger(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        if pointer.kind != PointerKind::Finger {
            return false;
        }
        let at = match self.axis {
            ScrollAxis::Horizontal => pointer.position.x,
            ScrollAxis::Vertical => pointer.position.y,
        };
        match pointer.phase {
            PointerPhase::Down => {
                self.finger = self.in_region(pointer.position).then_some(FingerDrag {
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
        self.offset = (finger.offset_before - f64::from(moved)).clamp(0.0, self.farthest_offset());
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
                self.momentum = Some(Momentum::new(time, self.offset, speed));
                self.motion = ScrollerMotion::Decelerating;
                self.frame_wanted = true;
            }
            None => self.motion = ScrollerMotion::Settled,
        }
    }
}
