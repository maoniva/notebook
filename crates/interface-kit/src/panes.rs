use std::rc::Rc;

use geometry::{Point, Rect, Size, Vector};
use host_contract::{HostTime, PointerEvent, PointerPhase};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::animation::{Animated, AnimatedState, Goal, Motion, SettleTimes, animated};
use crate::scroll_view::momentum::momentum_distance;
use crate::view_tree::{GroupNumbers, LayerKind, Length, PanesParts, Placing, Style, View, column};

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
/// It holds the width they are laid out at, how far right of their laid-out place a finger or a settle has moved
/// them, an animated value, the pane they rest on or head for, and the finger on them. It is made in a set-up, read and
/// moved by the panes' view, which takes the finger, and moved by their [`Panes`].
#[derive(Clone, Copy, Debug)]
pub struct PanesPlace {
    width: Reactive<f32>,
    goal: Reactive<Goal>,
    shift: Animated,
    shown: Reactive<usize>,
    touch: Reactive<Option<PaneTouch>>,
}

const SETTLE: SettleTimes = SettleTimes { frequency: 18 };
const STILL_WITHIN: f64 = 0.1;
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
        shown: Reactive::new("panes shown", 0),
        touch: Reactive::new("panes touch", None),
    }
}

impl PanesPlace {
    fn shift(self) -> f64 {
        self.shift.place()
    }

    fn shown(self) -> usize {
        self.shown.get_untracked_for_kit()
    }

    pub(crate) fn is_live(self) -> bool {
        self.touch.is_live()
    }

    pub(crate) fn is_touched(self) -> bool {
        self.touch.get_untracked_for_kit().is_some()
    }

    pub(crate) fn holds(self, pointer: host_contract::PointerId) -> bool {
        self.touch_of(pointer).is_some()
    }

    fn touch_of(self, pointer: host_contract::PointerId) -> Option<PaneTouch> {
        self.touch
            .get_untracked_for_kit()
            .filter(|touch| touch.pointer == pointer)
    }

    fn rest_on(self, shares: &[f64], pane: usize) -> f64 {
        self.shown.set(pane);
        self.touch.set(None);
        self.resting_shift(shares, pane)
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

    pub(crate) fn take_finger(
        self,
        shares: &[f64],
        pointer: &PointerEvent,
        may_pan: bool,
        time: HostTime,
    ) -> PanesResponse {
        match pointer.phase {
            PointerPhase::Down if self.touch.get_untracked_for_kit().is_none() => {
                if self.shift.is_running() {
                    self.shift.hold_at(self.shift());
                }
                self.touch.set(Some(PaneTouch::new(
                    pointer.pointer,
                    pointer.position,
                    may_pan,
                )));
                PanesResponse::default()
            }
            PointerPhase::Move => self.move_finger(shares, pointer, time),
            PointerPhase::Up | PointerPhase::Cancel => self.lift_finger(shares, pointer, time),
            _ => PanesResponse::default(),
        }
    }

    fn let_go_where_held(self) {
        if self.shift.state() == AnimatedState::Held {
            self.shift.let_go(self.shift(), 0.0);
        }
    }

    fn move_finger(self, shares: &[f64], pointer: &PointerEvent, time: HostTime) -> PanesResponse {
        let current = self.shift();
        let reach = self.reach_from(shares, current);
        let Some(mut touch) = self.touch_of(pointer.pointer) else {
            return PanesResponse::default();
        };
        let x = pointer.position.x;
        let pan_started = touch.starts_pan(pointer.position);
        if pan_started {
            touch.pan = Some(PanesPan::new(x, current, reach, time));
        }
        let shift = touch.pan.as_mut().map(|pan| pan.follow(x, time));
        self.touch.set(Some(touch));
        let Some(shift) = shift else {
            return PanesResponse::default();
        };
        self.shift.hold_at(shift);
        PanesResponse {
            taken: true,
            pan_started,
            settled: None,
        }
    }

    fn lift_finger(self, shares: &[f64], pointer: &PointerEvent, time: HostTime) -> PanesResponse {
        let Some(touch) = self.touch_of(pointer.pointer) else {
            return PanesResponse::default();
        };
        self.touch.set(None);
        let Some(mut pan) = touch.pan else {
            self.let_go_where_held();
            return PanesResponse::default();
        };
        let shift = if pointer.phase == PointerPhase::Up {
            pan.lift(pointer.position.x, time)
        } else {
            self.shift()
        };
        let speed = if pointer.phase == PointerPhase::Up && !pan.against_an_end {
            pan.windowed_speed_at_lift(time)
        } else {
            0.0
        };
        let resting = self.resting_shifts(shares);
        let goal = goal_after_pan(shift, speed, &pan, &resting);
        let shown = resting
            .iter()
            .position(|place| same_place(*place, goal))
            .unwrap_or_else(|| self.shown());
        self.shown.set(shown);
        self.goal.set(settling_at(goal));
        self.shift.let_go(shift, speed);
        PanesResponse {
            taken: true,
            pan_started: false,
            settled: Some(shown),
        }
    }

    fn resting_shifts(self, shares: &[f64]) -> Vec<f64> {
        (0..shares.len())
            .map(|pane| self.resting_shift(shares, pane))
            .collect()
    }

    fn resting_shift(self, shares: &[f64], pane: usize) -> f64 {
        let area_width = self.width.get_untracked_for_kit();
        let width = f64::from(area_width);
        let lefts = pane_lefts(shares, area_width);
        let total = lefts.last().map_or(0.0, |(left, last)| left + last);
        let left = lefts.get(pane).map_or(0.0, |(left, _)| *left);
        (-left).max(width - total).min(0.0)
    }

    fn reach_from(self, shares: &[f64], current: f64) -> Reach {
        let resting = self.resting_shifts(shares);
        let shown = self.shown();
        let final_pane = resting.len().saturating_sub(1);
        let least = resting.get((shown + 1).min(final_pane)).copied();
        let most = resting.get(shown.saturating_sub(1)).copied();
        Reach {
            least: least.unwrap_or(current).min(current),
            most: most.unwrap_or(current).max(current),
        }
    }
}

/// Panes side by side, of which the view shows one, or the last ones where they are narrower than it, and which a
/// finger pans between.
///
/// Each pane is as wide as its share of the view's width, from the left. The panes rest with a pane's left edge at the
/// view's left edge, or with the last pane's right edge at the view's right edge where the panes after it are too
/// narrow to fill the view. A finger's sideways pan moves them, one pane either way from the one they rested on, and on
/// letting go they head, as a paged scroll view does, for the resting place nearest where a scroll's momentum would
/// bring them at the finger's speed over its last 50 ms, at most one pane from where the pan began, on a spring of
/// frequency 18 damped just enough not to overshoot, which carries on at the finger's speed ([`Motion::Settle`]). A
/// touch while they settle holds them where they show. The panes keep their widths, so nothing is laid out again as
/// they move, and their view moves them by their groups' offsets alone.
///
/// Its user makes the panes' [`PanesPlace`] in a set-up and hands it to the [`panes`] view, which takes a finger's
/// pan once it is [`View::panned_by_finger`]. The user tells the `Panes` the room and which pane to show, and reads
/// where each pane lies.
#[derive(Clone, Debug)]
pub struct Panes {
    place: PanesPlace,
    shares: &'static [f64],
    room: PanesRoom,
}

impl Panes {
    /// Panes of `shares` of the view's width, at `place`, in `room`, resting on the pane `shown`.
    #[must_use]
    pub fn new(place: PanesPlace, shares: &'static [f64], room: PanesRoom, shown: usize) -> Self {
        let mut panes = Self {
            place,
            shares,
            room,
        };
        place.width.set(room.area.width);
        panes.jump_to(shown);
        panes
    }

    /// The room, sent again whenever it changes. A new width puts the panes at their resting place at once.
    pub fn lay_out(&mut self, room: PanesRoom) {
        let before = std::mem::replace(&mut self.room, room);
        if before.area.width.total_cmp(&room.area.width).is_ne() {
            self.place.width.set(room.area.width);
            self.jump_to(self.place.shown());
        }
    }

    /// Shows the pane `pane`: the panes head for its resting place on the spring, or go there at once with less
    /// motion.
    pub fn show(&mut self, pane: usize) {
        if pane == self.place.shown() {
            return;
        }
        if self.room.reduce_motion {
            self.jump_to(pane);
            return;
        }
        let shift = self.place.rest_on(self.shares, pane);
        self.place.head_for(shift);
    }

    /// Puts the panes at the resting place of the pane `pane` at once, with no spring.
    pub fn jump_to(&mut self, pane: usize) {
        let shift = self.place.rest_on(self.shares, pane);
        self.place.jump_to(shift);
    }

    /// Takes a finger's event at `time`, as the [`panes`] view does once it is [`View::panned_by_finger`]. As a touch
    /// goes down, `may_pan` says whether it may become a pan.
    pub fn handle_finger(
        &mut self,
        pointer: &PointerEvent,
        may_pan: bool,
        time: HostTime,
    ) -> PanesResponse {
        self.place.take_finger(self.shares, pointer, may_pan, time)
    }

    /// Whether nothing moves the panes without a finger.
    #[must_use]
    pub fn is_still(&self) -> bool {
        !self.place.shift.is_running() || self.place.shift.state() == AnimatedState::Held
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

fn goal_after_pan(shift: f64, speed: f64, pan: &PanesPan, resting: &[f64]) -> f64 {
    let projected_rest = shift + momentum_distance(speed);
    let nearest_to = |target: f64| {
        move |one: &(usize, f64), other: &(usize, f64)| {
            (one.1 - target).abs().total_cmp(&(other.1 - target).abs())
        }
    };
    let began_on = resting
        .iter()
        .copied()
        .enumerate()
        .min_by(nearest_to(pan.shift_from))
        .map_or(0, |(pane, _)| pane);
    resting
        .iter()
        .copied()
        .enumerate()
        .filter(|(pane, place)| {
            pane.abs_diff(began_on) <= 1 && (pan.reach.least..=pan.reach.most).contains(place)
        })
        .min_by(nearest_to(projected_rest))
        .map_or(shift, |(_, place)| place)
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
/// so that a pan or a settle moves the panes and draws nothing again. The view knows nothing of what its panes hold.
/// Their [`Panes`] moves them to a pane, and the view moves them itself with a finger once it is
/// [`View::panned_by_finger`].
#[must_use]
pub fn panes<A: 'static>(place: PanesPlace, panes: Vec<Pane<A>>) -> View<A> {
    let shares: Rc<[f64]> = panes.iter().map(|pane| pane.share).collect();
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
    let mut view = column(children).named("panes").style(Style {
        width: Length::Fill,
        height: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    });
    view.panes = Some(PanesParts {
        place,
        shares,
        finger_pan: None,
    });
    view
}
