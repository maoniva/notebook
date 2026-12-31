use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, PointerId, ScrollAxis, ScrollBar, Scroller,
    ScrollerMotion, ScrollerMove, ScrollerName, Scrolling,
};

use crate::animation::DragAxis;

mod app_scrolling;
pub mod axis;
mod end_held;
pub mod momentum;

use axis::AlongAxis;
use end_held::EndHeld;
use momentum::{MOMENTUM_REFRESH_INTERVAL, Momentum, SpeedTrack};

/// How far a finger moves along a scroller's region before its touch becomes a drag of it.
pub const FINGER_DRAG_DISTANCE: f32 = 10.0;

const LARGEST_OFFSET_ROUNDING_IN_POINTS: f64 = 1.0;

/// What the way a pointer went from where it was pressed makes of its press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressedMove {
    /// It has not gone [`FINGER_DRAG_DISTANCE`] either way yet.
    TooShort,
    /// It went more along the axis than across it.
    Along,
    /// It went across the axis at least as far as along it.
    Across,
}

/// What a pointer pressed at `from` and now at `to` has made of its press, for a drag along `axis`.
pub fn pressed_move(axis: DragAxis, from: Point, to: Point) -> PressedMove {
    let (along, across) = axis.along_and_across(from, to);
    let (along, across) = (along.abs(), across.abs());
    if along.max(across) < FINGER_DRAG_DISTANCE {
        PressedMove::TooShort
    } else if along > across {
        PressedMove::Along
    } else {
        PressedMove::Across
    }
}

/// Whether `event` is the host's move of one of its scrollers.
///
/// Only a kit scroller of that name takes it, so code above the kit can pass it on to its kit scrollers
/// without naming the host's scrollers.
#[must_use]
pub const fn is_host_scroller_move(event: &HostEvent) -> bool {
    matches!(event.kind, HostEventKind::ScrollerMoved { .. })
}

/// What turns scrolling into the motion of one region along one axis, whichever way the host scrolls, for the scroll
/// view or the leaf that holds it. It draws and describes nothing.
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
pub struct KitScroller {
    name: ScrollerName,
    axis: ScrollAxis,
    scroll_bar: ScrollBar,
    scrolling: Option<Scrolling>,
    place: Option<KitScrollerPlace>,
    offset: f64,
    motion: ScrollerMotion,
    move_asked: Option<ScrollerMove>,
    told: Option<Scroller>,
    offset_put_unanswered: Option<f64>,
    gesture: Option<Gesture>,
    speed: Option<SpeedTrack>,
    momentum: Option<Momentum>,
    finger: Option<FingerDrag>,
    pixels_carried: f32,
    kept_within_ends: bool,
    holds_end_under_motion: bool,
    end_held: Option<EndHeld>,
    frame_wanted: bool,
    wake: Option<HostTime>,
}

/// Where a kit scroller lies, how long its content is, and how far one line of a wheel that clicks moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitScrollerPlace {
    /// Where it lies in the app area, and takes the gestures that start there.
    pub region: Rect,
    /// How long its content is along its axis.
    pub content_length: f64,
    /// How far one line of a wheel that clicks moves it, in pixels.
    pub line_length: f32,
}

/// How far a scroll view's content is scrolled, and the farthest it can be, an end held under a motion included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrolledRange {
    axis: ScrollAxis,
    offset: f64,
    farthest_offset: f64,
}

impl ScrolledRange {
    /// What `rect`, which lies in the content as it is scrolled now, covers over every offset the content can have.
    pub fn sweep(self, rect: Rect) -> Rect {
        let to_farthest = pixels_from_f64(self.offset - self.farthest_offset);
        let swept = self.axis.move_along(pixels_from_f64(self.farthest_offset));
        Rect::new(
            rect.origin.moved_by(self.axis.move_along(to_farthest)),
            Size::new(rect.size.width + swept.x, rect.size.height + swept.y),
        )
    }
}

/// What a kit scroller did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KitScrollerResponse {
    /// The event was the kit scroller's, so nothing under it takes it.
    pub taken: bool,
    /// Its offset moved, so what it scrolls needs drawing again.
    pub moved: bool,
    /// The event was the host's settled answer to an offset the app put its scroller at, less than a point from there,
    /// as a platform that rounds a scroll view's offset gives, so that the person made no scroll.
    pub only_rounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Undecided,
    Taken,
    Declined,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FingerDrag {
    pointer: PointerId,
    pressed_at: f32,
    offset_before: f64,
    dragging: bool,
}

impl KitScroller {
    /// A kit scroller named `name`, scrolling along `axis`, with the platform's scroll bar when `scroll_bar` is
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
            offset_put_unanswered: None,
            gesture: None,
            speed: None,
            momentum: None,
            finger: None,
            pixels_carried: 0.0,
            kept_within_ends: false,
            holds_end_under_motion: false,
            end_held: None,
            frame_wanted: false,
            wake: None,
        }
    }

    #[must_use]
    pub(crate) const fn holding_end_under_motion(mut self) -> Self {
        self.holds_end_under_motion = true;
        self
    }

    pub(crate) const fn name(&self) -> ScrollerName {
        self.name
    }

    /// Follows a host whose scrolling ability is `scrolling`, as the host's state says: what [`Self::handle_event`]
    /// does with a [`HostEventKind::Started`] or [`HostEventKind::StateChanged`].
    pub const fn set_scrolling(&mut self, scrolling: Scrolling) {
        self.scrolling = Some(scrolling);
    }

    /// Puts it where `place` says, keeping its offset within its ends while nothing moves it. Called again whenever
    /// any of it changes; the next drain tells the host.
    pub fn place(&mut self, place: KitScrollerPlace) {
        let farthest_before = self.farthest_offset();
        self.place = Some(place);
        self.hold_end_under_motion(farthest_before);
        self.keep_offset_within_ends_at_rest();
    }

    fn keep_offset_within_ends_at_rest(&mut self) {
        if self.motion == ScrollerMotion::Settled {
            let kept = self.offset.clamp(0.0, self.farthest_offset());
            if kept.total_cmp(&self.offset).is_ne() {
                self.carry_motion_by(kept - self.offset);
                self.offset = kept;
                self.kept_within_ends = true;
            }
        }
    }

    /// It stops taking input, stops moving, and the host's scroller is removed, until the next [`Self::place`].
    pub const fn hide(&mut self) {
        self.place = None;
        self.end_held = None;
        self.stop();
    }

    pub(crate) const fn is_placed(&self) -> bool {
        self.place.is_some()
    }

    pub(crate) fn scrolled_range(&self, region: Size, content_length: f64) -> ScrolledRange {
        ScrolledRange {
            axis: self.axis,
            offset: self.offset,
            farthest_offset: self.farthest_offset_with_end_held(region, content_length),
        }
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
    pub fn handle_event(&mut self, event: &HostEvent) -> KitScrollerResponse {
        let before = self.offset;
        let mut only_rounded = false;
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
                let offset_put = self.offset_put_unanswered.take();
                only_rounded = *motion == ScrollerMotion::Settled
                    && offset_put.is_some_and(|put| {
                        (put - *scroller_offset).abs() < LARGEST_OFFSET_ROUNDING_IN_POINTS
                    });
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
        KitScrollerResponse {
            taken,
            moved,
            only_rounded,
        }
    }

    /// Moves its own momentum on to `time`, the time of the frame about to be drawn, in whole pixels. It asks for
    /// the next frame when its next whole pixel comes within a refresh, and otherwise waits for that pixel with a
    /// wake, so that no frame is drawn in which it did not move; it stops at either end and after its last pixel. An
    /// end held under a motion that is over eases on to the content's own, whichever way the host scrolls.
    pub fn advance(&mut self, time: HostTime) {
        if let Some(momentum) = self.momentum {
            self.follow_momentum(momentum, time);
        }
        self.ease_to_own_end_once_settled(time);
    }

    fn follow_momentum(&mut self, momentum: Momentum, time: HostTime) {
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

    /// Whether it is dragged, decelerating, animating or settled, whoever moves it.
    #[must_use]
    pub const fn motion(&self) -> ScrollerMotion {
        self.motion
    }

    /// The requests it has for the host: its scroller, set or removed, with [`Scrolling::HostScroller`], and a
    /// frame while its own momentum moves it, or while a held end eases to the content's own once the motion is over. A
    /// move by input or by the host's scroller is the user's to draw, as [`KitScrollerResponse::moved`] says.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if std::mem::take(&mut self.frame_wanted) || self.held_end_is_at_rest() {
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
            extent: self.extent_with_end_held(place.region.size, place.content_length),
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
        if moved.is_some() || self.told.is_none() {
            self.offset_put_unanswered = Some(self.offset);
        }
        self.told = Some(scroller);
        requests.push(HostRequest::SetScroller(scroller));
    }

    pub(crate) fn is_scrolled_by_the_app(&self) -> bool {
        self.makes_momentum()
    }

    pub(crate) fn is_at_start_of_app_scrolling(&self) -> bool {
        self.makes_momentum() && self.offset <= 0.0
    }

    pub(crate) fn is_at_end_past_start(&self) -> bool {
        self.is_placed()
            && self.offset > 0.0
            && self.offset > self.farthest_offset() - LARGEST_OFFSET_ROUNDING_IN_POINTS
    }

    fn makes_momentum(&self) -> bool {
        self.scrolling == Some(Scrolling::AppMomentum) && self.place.is_some()
    }

    pub(crate) fn farthest_offset(&self) -> f64 {
        self.place.map_or(0.0, |place| {
            self.farthest_offset_with_end_held(place.region.size, place.content_length)
        })
    }

    fn farthest_offset_with_end_held(&self, region: Size, content_length: f64) -> f64 {
        self.farthest_offset_in(region, self.extent_with_end_held(region, content_length))
    }

    fn farthest_offset_in(&self, region: Size, content_length: f64) -> f64 {
        let length = self.axis.of_size(region);
        let farthest = (content_length - f64::from(length)).max(0.0);
        if self.makes_momentum() {
            farthest.floor()
        } else {
            farthest
        }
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

    fn scroll_by(&mut self, distance: f32) {
        self.pixels_carried += distance;
        let whole_pixels = self.pixels_carried.trunc();
        self.pixels_carried -= whole_pixels;
        self.offset = (self.offset + f64::from(whole_pixels)).clamp(0.0, self.farthest_offset());
    }
}
