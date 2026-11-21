use geometry::{Point, Rect, Vector};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, ScrollAxis, ScrollBar, Scroller,
    ScrollerMotion, ScrollerMove, ScrollerName, Scrolling,
};

mod app_scrolling;
mod momentum;

use momentum::{MOMENTUM_REFRESH_INTERVAL, Momentum, SpeedTrack};

/// How far a finger moves along a scroll view before its touch becomes a drag of the scroll view.
pub const FINGER_DRAG_DISTANCE: f32 = 10.0;

/// One region of the interface that scrolls along one axis, whichever way the host scrolls.
///
/// With [`Scrolling::HostScroller`] it is a scroller of the host's, named and described whole: it sends a
/// `SetScroller` whenever its place, its content or its offset changed, and follows the host's moves of its own
/// scroller, bounce included. With [`Scrolling::AppMomentum`] it sends no scroller and makes the scrolling itself:
/// from a wheel's lines, a trackpad's pixels and a finger's drag that start in its region, with momentum after the
/// fingers lift, stopping at either end. It moves in whole pixels then, carrying a fraction of a pixel to the next
/// scroll. Either way the code above it reads one offset.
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
    pixels_carried: f32,
    kept_within_ends: bool,
    frame_wanted: bool,
    wake: Option<HostTime>,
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
            pixels_carried: 0.0,
            kept_within_ends: false,
            frame_wanted: false,
            wake: None,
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
                self.kept_within_ends = true;
            }
        }
    }

    /// It stops taking input, stops moving, and the host's scroller is removed, until the next [`Self::place`].
    pub const fn hide(&mut self) {
        self.place = None;
        self.stop();
    }

    /// Moves it to `offset`, applied as `moved` says. A [`ScrollerMove::KeepMotion`] carries a drag or a momentum
    /// under way along by the same distance and keeps how far past an end the offset lies. With
    /// [`Scrolling::AppMomentum`], a [`ScrollerMove::Animate`] is kept within its ends and carries its own momentum
    /// along from there, as the platform's scrollers carry on through an animated move. Any other move is kept within
    /// its ends and stops any motion.
    pub fn move_to(&mut self, offset: f64, moved: ScrollerMove) {
        self.kept_within_ends = false;
        if moved == ScrollerMove::KeepMotion {
            self.carry_motion_by(offset - self.offset);
            self.offset = offset;
        } else if moved == ScrollerMove::Animate && self.makes_momentum() {
            let kept = offset.clamp(0.0, self.farthest_offset());
            self.carry_motion_by(kept - self.offset);
            self.offset = kept;
        } else {
            self.offset = offset.clamp(0.0, self.farthest_offset());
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
            HostEventKind::Wake => {
                let due = self.wake.is_some_and(|wake| wake <= event.time);
                if due {
                    self.wake = None;
                    self.frame_wanted = true;
                }
                due
            }
            _ => false,
        };
        let moved = before.total_cmp(&self.offset).is_ne();
        ScrollResponse { taken, moved }
    }

    /// Moves its own momentum on to `time`, the time of the frame about to be drawn, in whole pixels. It asks for
    /// the next frame when its next whole pixel comes within a refresh, and otherwise waits for that pixel with a
    /// wake, so that no frame is drawn in which it did not move; it stops at either end and after its last pixel.
    pub fn advance(&mut self, time: HostTime) {
        let Some(momentum) = self.momentum else {
            return;
        };
        self.wake = None;
        let farthest = self.farthest_offset();
        let offset = momentum.offset_at(time);
        self.offset = offset.clamp(0.0, farthest);
        let at_end = if momentum.moves_forward() {
            offset >= farthest
        } else {
            offset <= 0.0
        };
        let next_pixel = momentum.next_whole_pixel_after(time).filter(|_| !at_end);
        match next_pixel {
            None => {
                self.momentum = None;
                self.motion = ScrollerMotion::Settled;
                self.frame_wanted = false;
            }
            Some(next) if next.0.saturating_sub(time.0) <= MOMENTUM_REFRESH_INTERVAL => {
                self.frame_wanted = true;
            }
            Some(next) => {
                self.frame_wanted = false;
                self.wake = Some(next);
            }
        }
    }

    /// When its own momentum next moves it a whole pixel, while that is further than a refresh away: the time its
    /// user asks the host to wake at, along with its other wakes.
    #[must_use]
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.wake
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
            self.kept_within_ends = false;
            return;
        }
        let Some(place) = self.place else {
            if self.told.take().is_some() {
                requests.push(HostRequest::RemoveScroller(self.name));
            }
            self.move_asked = None;
            self.kept_within_ends = false;
            return;
        };
        let moved = self
            .move_asked
            .take()
            .or_else(|| std::mem::take(&mut self.kept_within_ends).then_some(ScrollerMove::Jump));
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
            let farthest = (place.content_length - f64::from(length)).max(0.0);
            if self.makes_momentum() {
                farthest.floor()
            } else {
                farthest
            }
        })
    }

    const fn stop(&mut self) {
        self.gesture = None;
        self.speed = None;
        self.momentum = None;
        self.finger = None;
        self.wake = None;
        self.motion = ScrollerMotion::Settled;
    }

    fn carry_motion_by(&mut self, distance: f64) {
        if let Some(momentum) = self.momentum.as_mut() {
            momentum.carry_by(distance);
        }
        if let Some(finger) = self.finger.as_mut() {
            finger.offset_before += distance;
        }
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

    fn scroll_by(&mut self, distance: f32) {
        self.pixels_carried += distance;
        let whole_pixels = self.pixels_carried.trunc();
        self.pixels_carried -= whole_pixels;
        self.offset = (self.offset + f64::from(whole_pixels)).clamp(0.0, self.farthest_offset());
    }
}
