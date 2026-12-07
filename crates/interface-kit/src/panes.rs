use geometry::{Point, Rect, Size, Vector};
use host_contract::{HostTime, PointerEvent, PointerPhase};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::animation::{Animated, AnimatedState, Goal, Motion, SettleTimes, animated};
use crate::view_tree::{GroupNumbers, LayerKind, Length, Placing, Style, View, column};

mod pane_touch;

use pane_touch::{PaneTouch, PanesPan, Reach};

/// The room the panes have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanesRoom {
    /// The size of the view the panes show in: the screen.
    pub area: Size,
    /// Whether the person asked for less motion, so that the panes move to a pane at once.
    pub reduce_motion: bool,
}

/// What the panes did with a finger's event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanesResponse {
    /// The event moved the panes as part of a pan, or ended one.
    pub taken: bool,
    /// A pan started with this event, so that whatever else the touch had begun is dropped.
    pub pan_started: bool,
    /// A pan ended, leaving this pane shown as the panes settle.
    pub settled: Option<usize>,
}

/// Where one pane lies at a moment: `content` where it is laid out, at its whole width, and `shown` the part of the
/// view it covers, empty when it is out of sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanePlace {
    /// Where its content is laid out, at its whole width.
    pub content: Rect,
    /// The part of the view it covers now.
    pub shown: Rect,
}

/// Where the panes lie.
///
/// It holds the width they are laid out at, and how far right of their laid-out place a finger or a settle has moved
/// them, an animated value. It is made in a set-up, and read by the panes' view and moved by their [`Panes`].
#[derive(Clone, Copy, Debug)]
pub struct PanesPlace {
    width: Reactive<f32>,
    goal: Reactive<Goal>,
    shift: Animated,
}

const SETTLE: SettleTimes = SettleTimes { frequency: 18 };
const STILL_WITHIN: f64 = 0.1;
const FLICK_SPEED: f64 = 250.0;
const SAME_PLACE_WITHIN: f64 = 0.01;

const fn settling_at(place: f64) -> Goal {
    Goal {
        place,
        motion: Motion::Settle(SETTLE),
    }
}

/// Makes the place of a set of panes, named `name`, in the current scope: laid out at no width, and still.
#[track_caller]
#[must_use]
pub fn panes_place(name: &'static str) -> PanesPlace {
    let goal = Reactive::new("panes goal", settling_at(0.0));
    PanesPlace {
        width: Reactive::new("panes width", 0.0),
        goal,
        shift: animated(name, goal, STILL_WITHIN),
    }
}

impl PanesPlace {
    /// How far right of their laid-out place the panes lie in this frame.
    #[must_use]
    pub fn shift(self) -> f64 {
        self.shift.place()
    }

    fn jump_to(self, place: f64) {
        self.goal.set(settling_at(place));
        self.shift.hold_at(place);
        self.shift.let_go(place, 0.0);
    }

    fn head_for(self, place: f64) {
        if self.shift.state() == AnimatedState::Held {
            self.shift.let_go(self.shift.place(), 0.0);
        }
        self.goal.set(settling_at(place));
    }
}

/// Panes side by side, of which the view shows one, or the last ones where they are narrower than it, and which a
/// finger pans between.
///
/// Each pane is as wide as its share of the view's width, from the left. The panes rest with a pane's left edge at the
/// view's left edge, or with the last pane's right edge at the view's right edge where the panes after it are too
/// narrow to fill the view. A finger's sideways pan moves them, one pane either way from the one they rested on, and on
/// letting go they head for the nearest resting place, or the next one for a flick faster than 250 a second, on a
/// spring of frequency 18 damped just enough not to overshoot, which carries on at the finger's speed
/// ([`Motion::Settle`]). A touch while they settle holds them where they show. The panes keep their widths, so nothing
/// is laid out again as they move, and their view moves them by their groups' offsets alone.
///
/// Its user makes the panes' [`PanesPlace`] in a set-up and hands it to the [`panes`] view, tells it the room and
/// which pane to show, passes it a finger's events, saying of each touch as it goes down whether it may pan, and reads
/// where each pane lies.
#[derive(Clone, Debug)]
pub struct Panes {
    place: PanesPlace,
    shares: &'static [f64],
    room: PanesRoom,
    shown: usize,
    touch: Option<PaneTouch>,
}

impl Panes {
    /// Panes of `shares` of the view's width, at `place`, in `room`, resting on the pane `shown`.
    #[must_use]
    pub fn new(place: PanesPlace, shares: &'static [f64], room: PanesRoom, shown: usize) -> Self {
        let panes = Self {
            place,
            shares,
            room,
            shown,
            touch: None,
        };
        place.width.set(room.area.width);
        place.jump_to(panes.resting_shift(shown));
        panes
    }

    /// The room, sent again whenever it changes. A new width puts the panes at their resting place at once.
    pub fn lay_out(&mut self, room: PanesRoom) {
        let before = std::mem::replace(&mut self.room, room);
        if before.area.width.total_cmp(&room.area.width).is_ne() {
            self.touch = None;
            self.place.width.set(room.area.width);
            self.place.jump_to(self.resting_shift(self.shown));
        }
    }

    /// Shows the pane `pane`: the panes head for its resting place on the spring, or go there at once with less
    /// motion.
    pub fn show(&mut self, pane: usize) {
        if pane == self.shown {
            return;
        }
        if self.room.reduce_motion {
            self.jump_to(pane);
            return;
        }
        self.shown = pane;
        self.touch = None;
        self.place.head_for(self.resting_shift(pane));
    }

    /// Puts the panes at the resting place of the pane `pane` at once, with no spring.
    pub fn jump_to(&mut self, pane: usize) {
        self.shown = pane;
        self.touch = None;
        self.place.jump_to(self.resting_shift(pane));
    }

    /// Takes a finger's event at `time`. As a touch goes down, `may_pan` says whether it may become a pan, and a touch
    /// while the panes settle holds them; a pan starts once the finger has gone 12 from there, further sideways than up
    /// or down, and moves the panes with the finger until it lifts.
    pub fn handle_finger(
        &mut self,
        pointer: &PointerEvent,
        may_pan: bool,
        time: HostTime,
    ) -> PanesResponse {
        match pointer.phase {
            PointerPhase::Down if self.touch.is_none() => {
                if self.place.shift.is_running() {
                    self.place.shift.hold_at(self.place.shift());
                }
                self.touch = Some(PaneTouch::new(pointer.pointer, pointer.position, may_pan));
                PanesResponse::default()
            }
            PointerPhase::Move => self.move_finger(pointer, time),
            PointerPhase::Up | PointerPhase::Cancel => self.lift_finger(pointer, time),
            _ => PanesResponse::default(),
        }
    }

    /// Gives up the touch that is down before it has become a pan, as when what lies under the finger takes its move,
    /// letting the panes settle on as a lift would.
    pub fn let_touch_go(&mut self) {
        if self.touch.take_if(|touch| touch.pan.is_none()).is_some() {
            self.let_go_where_held();
        }
    }

    /// The pane the panes rest on, or head for.
    #[must_use]
    pub const fn shown(&self) -> usize {
        self.shown
    }

    /// Whether nothing moves the panes without a finger.
    #[must_use]
    pub fn is_still(&self) -> bool {
        !self.place.shift.is_running() || self.place.shift.state() == AnimatedState::Held
    }

    /// Whether a pan moves the panes now.
    #[must_use]
    pub fn is_panning(&self) -> bool {
        self.touch.is_some_and(|touch| touch.pan.is_some())
    }

    /// Where each pane lies now, from the left.
    #[must_use]
    pub fn places(&self) -> Vec<PanePlace> {
        let area = self.room.area;
        let shift = geometry::pixels_from_f64(self.place.shift());
        pane_lefts(self.shares, area.width)
            .into_iter()
            .map(|(left, width)| {
                let left = geometry::pixels_from_f64(left) + shift;
                let width = geometry::pixels_from_f64(width);
                let shown_left = left.clamp(0.0, area.width);
                let shown_right = (left + width).clamp(0.0, area.width);
                PanePlace {
                    content: Rect::new(Point::new(left, 0.0), Size::new(width, area.height)),
                    shown: Rect::new(
                        Point::new(shown_left, 0.0),
                        Size::new(shown_right - shown_left, area.height),
                    ),
                }
            })
            .collect()
    }

    fn let_go_where_held(&self) {
        if self.place.shift.state() == AnimatedState::Held {
            self.place.shift.let_go(self.place.shift(), 0.0);
        }
    }

    fn move_finger(&mut self, pointer: &PointerEvent, time: HostTime) -> PanesResponse {
        let current = self.place.shift();
        let reach = self.reach_from(current);
        let Some(touch) = self
            .touch
            .as_mut()
            .filter(|touch| touch.pointer == pointer.pointer)
        else {
            return PanesResponse::default();
        };
        let x = pointer.position.x;
        let pan_started = touch.starts_pan(pointer.position);
        if pan_started {
            touch.pan = Some(PanesPan::new(x, current, reach, time));
        }
        let Some(pan) = touch.pan.as_mut() else {
            return PanesResponse::default();
        };
        let shift = pan.follow(x, time);
        self.place.shift.hold_at(shift);
        PanesResponse {
            taken: true,
            pan_started,
            settled: None,
        }
    }

    fn lift_finger(&mut self, pointer: &PointerEvent, time: HostTime) -> PanesResponse {
        if self
            .touch
            .is_none_or(|touch| touch.pointer != pointer.pointer)
        {
            return PanesResponse::default();
        }
        let touch = self.touch.take();
        let Some(mut pan) = touch.and_then(|touch| touch.pan) else {
            self.let_go_where_held();
            return PanesResponse::default();
        };
        let shift = if pointer.phase == PointerPhase::Up {
            pan.follow(pointer.position.x, time)
        } else {
            self.place.shift()
        };
        let speed = if pointer.phase == PointerPhase::Up && !pan.against_an_end {
            pan.speed()
        } else {
            0.0
        };
        let resting = self.resting_shifts();
        let goal = goal_after_pan(shift, speed, pan.reach, &resting);
        self.shown = resting
            .iter()
            .position(|place| same_place(*place, goal))
            .unwrap_or(self.shown);
        self.place.goal.set(settling_at(goal));
        self.place.shift.let_go(shift, speed);
        PanesResponse {
            taken: true,
            pan_started: false,
            settled: Some(self.shown),
        }
    }

    fn resting_shifts(&self) -> Vec<f64> {
        (0..self.shares.len())
            .map(|pane| self.resting_shift(pane))
            .collect()
    }

    fn resting_shift(&self, pane: usize) -> f64 {
        let width = f64::from(self.room.area.width);
        let lefts = pane_lefts(self.shares, self.room.area.width);
        let total = lefts.last().map_or(0.0, |(left, last)| left + last);
        let left = lefts.get(pane).map_or(0.0, |(left, _)| *left);
        (-left).max(width - total).min(0.0)
    }

    fn reach_from(&self, current: f64) -> Reach {
        let resting = self.resting_shifts();
        let final_pane = resting.len().saturating_sub(1);
        let least = resting.get((self.shown + 1).min(final_pane)).copied();
        let most = resting.get(self.shown.saturating_sub(1)).copied();
        Reach {
            least: least.unwrap_or(current).min(current),
            most: most.unwrap_or(current).max(current),
        }
    }
}

fn pane_lefts(shares: &[f64], width: f32) -> Vec<(f64, f64)> {
    let width = f64::from(width);
    let mut left = 0.0;
    shares
        .iter()
        .map(|share| {
            let pane_width = width * share;
            let place = (left, pane_width);
            left += pane_width;
            place
        })
        .collect()
}

fn goal_after_pan(shift: f64, speed: f64, reach: Reach, resting: &[f64]) -> f64 {
    let reachable: Vec<f64> = resting
        .iter()
        .copied()
        .filter(|place| (reach.least..=reach.most).contains(place))
        .collect();
    let nearest = |places: &[f64]| {
        places
            .iter()
            .copied()
            .min_by(|one, other| (one - shift).abs().total_cmp(&(other - shift).abs()))
    };
    let goal = if speed.abs() > FLICK_SPEED {
        let ahead: Vec<f64> = reachable
            .iter()
            .copied()
            .filter(|place| (place - shift) * speed > 0.0)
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
    goal.unwrap_or(shift)
}

fn same_place(one: f64, other: f64) -> bool {
    (one - other).abs() < SAME_PLACE_WITHIN
}

/// One of the panes of a [`panes`] view: its name, which a script and a failing check name it by, its share of the
/// view's width, and what it shows, a component the app sets up.
#[derive(Debug)]
pub struct Pane<A> {
    /// Its name.
    pub name: &'static str,
    /// Its share of the view's width.
    pub share: f64,
    /// What it shows.
    pub view: View<A>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PaneLaidOut {
    left: f32,
    width: f32,
}

const fn pane_style(laid_out: PaneLaidOut) -> Style {
    Style {
        width: Length::Fixed(laid_out.width),
        height: Length::Fill,
        placing: Placing::At(Point::new(laid_out.left, 0.0)),
        ..Style::COLUMN
    }
}

fn shifted(shift: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(geometry::pixels_from_f64(shift), 0.0),
        ..GroupNumbers::NONE
    }
}

/// The panes view: `panes` side by side over the whole of its parent, each as wide as its share of the view's width
/// and holding its view, a component of the app's, in a layer of the kind [`LayerKind::Pane`].
///
/// Each pane is laid out at its place from the view's left edge and moved by its group's offset, the shift of `place`,
/// so that a pan or a settle moves the panes and draws nothing again. The view knows nothing of what its panes hold;
/// their [`Panes`] moves them.
#[must_use]
pub fn panes<A: 'static>(place: PanesPlace, panes: Vec<Pane<A>>) -> View<A> {
    let width = place.width;
    let mut left_share = 0.0;
    let children = panes
        .into_iter()
        .map(|pane| {
            let (left, share) = (left_share, pane.share);
            left_share += share;
            let laid_out = derived_for_kit("pane laid out", move || {
                let width = f64::from(width.get());
                PaneLaidOut {
                    left: geometry::pixels_from_f64(width * left),
                    width: geometry::pixels_from_f64(width * share),
                }
            });
            column((pane.view,))
                .named(pane.name)
                .style_from(laid_out, |laid_out| pane_style(*laid_out))
                .group_numbers_from(place.shift, |shift| shifted(*shift))
                .layer(LayerKind::Pane)
        })
        .collect::<Vec<_>>();
    column(children).named("panes").style(Style {
        width: Length::Fill,
        height: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    })
}
