use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime, PointerEvent, PointerPhase};

use crate::{OpenSidebars, SidebarPlace, SidebarPlaces};

mod strip_spring;
mod strip_touch;

use strip_spring::{StripMotion, StripSpring};
use strip_touch::{Reach, StripPan, StripTouch};

/// The room the strip has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripRoom {
    /// The app area's size: the screen.
    pub area: Size,
    /// How far down from the top the platform draws over the app area, which the left part's hairline starts below.
    pub covered_top: f32,
    /// Whether the person asked for less motion, so that the strip moves to a sidebar at once.
    pub reduce_motion: bool,
}

/// What the strip did with a finger's event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StripResponse {
    /// The event moved the strip as part of a pan, or ended one.
    pub taken: bool,
    /// A pan started with this event, so that whatever else the touch had begun is dropped.
    pub pan_started: bool,
    /// A pan ended, leaving these sidebars open as the strip settles.
    pub settled_open: Option<OpenSidebars>,
}

/// The middle part and a sidebar on each side, laid side by side on one strip, of which the screen shows one.
///
/// The left sidebar is the whole width of the screen, the middle part the whole width, and the right sidebar 0.6 of
/// it.
///
/// One offset places the strip: the screen's width with the left sidebar open, 0 with neither, and -0.6 of the width
/// with the right sidebar open. A finger's sideways pan moves it, as far as the place it rested at allows, and on
/// letting go it heads for the nearest resting place, or the next one for a flick, on a critically damped spring that
/// carries on at the finger's speed. A touch while it settles holds it. The middle part keeps its width, so nothing
/// is laid out again as the strip moves.
///
/// Its user tells it the room and which sidebars are open, passes it a finger's events and the time, saying of each
/// touch as it goes down whether it may pan, and reads where each part lies.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarStrip {
    room: StripRoom,
    open: OpenSidebars,
    spring: StripSpring,
    touch: Option<StripTouch>,
    now: HostTime,
    requests: Vec<HostRequest>,
}

const RIGHT_SHARE: f64 = 0.6;
const FLICK_SPEED: f64 = 250.0;
const STILL_APART: f64 = 0.01;
const HAIRLINE_IN_FROM_THE_RIGHT: f32 = 9.0;
const HAIRLINE_HIDDEN_BELOW_THE_TOP: f32 = 40.0;
const HAIRLINE_FADES_IN_OVER: u16 = 48;

impl SidebarStrip {
    /// The strip resting on the middle part, in `room`.
    #[must_use]
    pub const fn new(room: StripRoom, time: HostTime) -> Self {
        Self {
            room,
            open: OpenSidebars {
                left: false,
                right: false,
            },
            spring: StripSpring::at_rest(0.0, time),
            touch: None,
            now: time,
            requests: Vec::new(),
        }
    }

    /// The room, sent again whenever it changes. A new width puts the strip at its resting place at once.
    pub fn lay_out(&mut self, room: StripRoom, time: HostTime) {
        self.advance(time);
        let before = std::mem::replace(&mut self.room, room);
        if before.area.width.total_cmp(&room.area.width).is_ne() {
            self.touch = None;
            self.spring
                .jump_to(self.resting_offset(self.open), self.now);
            self.requests.push(HostRequest::Frame);
        }
    }

    /// Follows which sidebars are open: the strip heads for its resting place on the spring, or goes there at once
    /// with less motion.
    pub fn set_open(&mut self, open: OpenSidebars, time: HostTime) {
        self.advance(time);
        if open == self.open {
            return;
        }
        if self.room.reduce_motion {
            self.jump_open(open, time);
            return;
        }
        self.open = open;
        self.touch = None;
        self.spring.head_for(self.resting_offset(open), self.now);
        self.requests.push(HostRequest::Frame);
    }

    /// Puts the strip at the resting place of `open` at once, with no spring.
    pub fn jump_open(&mut self, open: OpenSidebars, time: HostTime) {
        self.advance(time);
        self.open = open;
        self.touch = None;
        self.spring.jump_to(self.resting_offset(open), self.now);
        self.requests.push(HostRequest::Frame);
    }

    /// Takes a finger's event. As a touch goes down, `may_pan` says whether it may become a pan, and a touch while the
    /// strip settles holds it; a pan starts once the finger has gone 12 from there, further sideways than up or down,
    /// and moves the strip with the finger until it lifts.
    pub fn handle_finger(
        &mut self,
        pointer: &PointerEvent,
        may_pan: bool,
        time: HostTime,
    ) -> StripResponse {
        self.advance(time);
        match pointer.phase {
            PointerPhase::Down if self.touch.is_none() => {
                if !self.spring.is_still(self.now) {
                    self.spring.hold_at(self.spring.value(self.now), self.now);
                }
                self.touch = Some(StripTouch::new(pointer.pointer, pointer.position, may_pan));
                StripResponse::default()
            }
            PointerPhase::Move => self.move_finger(pointer),
            PointerPhase::Up | PointerPhase::Cancel => self.lift_finger(pointer),
            _ => StripResponse::default(),
        }
    }

    /// Gives up the touch that is down before it has become a pan, as when what lies under the finger takes its move,
    /// letting the strip settle on as a lift would.
    pub fn let_touch_go(&mut self, time: HostTime) {
        self.advance(time);
        if self.touch.take_if(|touch| touch.pan.is_none()).is_some() {
            self.spring.let_go(self.now);
        }
    }

    /// Moves the time on to `time`.
    pub fn advance(&mut self, time: HostTime) {
        self.now = self.now.max(time);
    }

    /// How far right the strip lies of where the middle part fills the screen.
    #[must_use]
    pub fn offset(&self) -> f32 {
        geometry::pixels_from_f64(self.spring.value(self.now))
    }

    /// Whether nothing moves without a finger, so that its user asks for frames only while it does.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.spring.is_still(self.now)
    }

    /// Whether a pan moves the strip now.
    #[must_use]
    pub fn is_panning(&self) -> bool {
        self.touch.is_some_and(|touch| touch.pan.is_some())
    }

    /// Where each part lies now.
    #[must_use]
    pub fn places(&self) -> SidebarPlaces {
        let width = self.room.area.width;
        let offset = self.offset();
        let left = self.part(offset - width, width);
        let right_width = geometry::pixels_from_f64(f64::from(width) * RIGHT_SHARE);
        let right = self.part(offset + width, right_width);
        SidebarPlaces {
            left: SidebarPlace {
                progress: (offset / width.max(1.0)).clamp(0.0, 1.0),
                ..left
            },
            middle: self.part(offset, width).content,
            right: SidebarPlace {
                progress: (-offset / right_width.max(1.0)).clamp(0.0, 1.0),
                ..right
            },
        }
    }

    /// Draws each sidebar that shows as a panel of `fill`: the right one with a hairline along its left edge, and the
    /// left one with a hairline 9 in from its right edge that fades in downwards over 48, from 40 below the covered
    /// top.
    pub fn draw(&self, fill: Colour, hairline: Colour, display_list: &mut DisplayList) {
        let places = self.places();
        for place in [places.left, places.right] {
            if place.shown.size.width > 0.0 {
                display_list.push(DisplayItem::FillRect {
                    rect: place.shown,
                    colour: fill,
                });
            }
        }
        let height = self.room.area.height;
        if places.right.shown.size.width > 0.0 {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(places.right.content.origin.x, 0.0),
                    Size::new(1.0, height),
                ),
                colour: hairline,
            });
        }
        let left_hairline = places.left.content.origin.x + places.left.content.size.width
            - HAIRLINE_IN_FROM_THE_RIGHT
            - 1.0;
        if places.left.shown.size.width > 0.0 && left_hairline >= 0.0 {
            self.draw_fading_hairline(left_hairline, hairline, display_list);
        }
    }

    /// Adds what it asks of the host since the last call: a frame while it moves.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if !self.is_still() {
            self.requests.push(HostRequest::Frame);
        }
        requests.append(&mut self.requests);
    }

    fn draw_fading_hairline(&self, x: f32, colour: Colour, display_list: &mut DisplayList) {
        let top = self.room.covered_top + HAIRLINE_HIDDEN_BELOW_THE_TOP;
        for step in 0..HAIRLINE_FADES_IN_OVER {
            let share = f32::from(step + 1) / f32::from(HAIRLINE_FADES_IN_OVER + 1);
            let alpha = geometry::whole_pixels_nearest(f64::from(f32::from(colour.alpha) * share));
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(Point::new(x, top + f32::from(step)), Size::new(1.0, 1.0)),
                colour: Colour {
                    alpha: u8::try_from(alpha).unwrap_or(colour.alpha),
                    ..colour
                },
            });
        }
        let solid_top = top + f32::from(HAIRLINE_FADES_IN_OVER);
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(x, solid_top),
                Size::new(1.0, (self.room.area.height - solid_top).max(0.0)),
            ),
            colour,
        });
    }

    fn part(&self, left: f32, width: f32) -> SidebarPlace {
        let area = self.room.area;
        let shown_left = left.clamp(0.0, area.width);
        let shown_right = (left + width).clamp(0.0, area.width);
        SidebarPlace {
            shown: Rect::new(
                Point::new(shown_left, 0.0),
                Size::new(shown_right - shown_left, area.height),
            ),
            content: Rect::new(Point::new(left, 0.0), Size::new(width, area.height)),
            progress: 0.0,
        }
    }

    fn move_finger(&mut self, pointer: &PointerEvent) -> StripResponse {
        let now = self.now;
        let resting = self.resting_offsets();
        let current = self.spring.value(now);
        let goal = self.spring.goal();
        let Some(touch) = self
            .touch
            .as_mut()
            .filter(|touch| touch.pointer == pointer.pointer)
        else {
            return StripResponse::default();
        };
        let x = pointer.position.x;
        let pan_started = touch.starts_pan(pointer.position);
        if pan_started {
            let reach = reach_from(goal, current, resting);
            touch.pan = Some(StripPan::new(x, current, reach, now));
        }
        let Some(pan) = touch.pan.as_mut() else {
            return StripResponse::default();
        };
        let offset = pan.follow(x, now);
        self.spring.hold_at(offset, now);
        self.requests.push(HostRequest::Frame);
        StripResponse {
            taken: true,
            pan_started,
            settled_open: None,
        }
    }

    fn lift_finger(&mut self, pointer: &PointerEvent) -> StripResponse {
        if self
            .touch
            .is_none_or(|touch| touch.pointer != pointer.pointer)
        {
            return StripResponse::default();
        }
        let touch = self.touch.take();
        let Some(mut pan) = touch.and_then(|touch| touch.pan) else {
            self.spring.let_go(self.now);
            return StripResponse::default();
        };
        if pointer.phase == PointerPhase::Up {
            pan.follow(pointer.position.x, self.now);
        }
        let offset = self.spring.value(self.now);
        let speed = if pointer.phase == PointerPhase::Up && !pan.against_an_end {
            pan.speed()
        } else {
            0.0
        };
        let goal = goal_after_pan(offset, speed, pan.reach, self.resting_offsets());
        self.open = self.open_at(goal);
        self.spring.set_off(
            StripMotion {
                start: offset,
                speed,
            },
            goal,
            self.now,
        );
        self.requests.push(HostRequest::Frame);
        StripResponse {
            taken: true,
            pan_started: false,
            settled_open: Some(self.open),
        }
    }

    fn resting_offsets(&self) -> [f64; 3] {
        let width = f64::from(self.room.area.width);
        [-width * RIGHT_SHARE, 0.0, width]
    }

    fn resting_offset(&self, open: OpenSidebars) -> f64 {
        let [right, middle, left] = self.resting_offsets();
        if open.left {
            left
        } else if open.right {
            right
        } else {
            middle
        }
    }

    fn open_at(&self, offset: f64) -> OpenSidebars {
        let [right, _, left] = self.resting_offsets();
        OpenSidebars {
            left: same_place(offset, left),
            right: same_place(offset, right),
        }
    }
}

fn reach_from(goal: f64, current: f64, [right, middle, left]: [f64; 3]) -> Reach {
    let (least, most) = if same_place(goal, left) {
        (middle, left)
    } else if same_place(goal, right) {
        (right, middle)
    } else {
        (right, left)
    };
    Reach {
        least: least.min(current),
        most: most.max(current),
    }
}

fn goal_after_pan(offset: f64, speed: f64, reach: Reach, resting: [f64; 3]) -> f64 {
    let reachable: Vec<f64> = resting
        .into_iter()
        .filter(|place| (reach.least..=reach.most).contains(place))
        .collect();
    let nearest = |places: &[f64]| {
        places
            .iter()
            .copied()
            .min_by(|one, other| (one - offset).abs().total_cmp(&(other - offset).abs()))
    };
    let goal = if speed.abs() > FLICK_SPEED {
        let ahead: Vec<f64> = reachable
            .iter()
            .copied()
            .filter(|place| (place - offset) * speed > 0.0)
            .collect();
        nearest(&ahead).or_else(|| {
            reachable
                .iter()
                .copied()
                .max_by(|one, other| (one * speed).total_cmp(&(other * speed)))
        })
    } else {
        nearest(&reachable)
    };
    goal.unwrap_or(offset)
}

fn same_place(one: f64, other: f64) -> bool {
    (one - other).abs() < STILL_APART
}
