use geometry::{Point, Rect, Size, Vector};
use host_contract::{HostTime, PointerEvent, PointerPhase};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::animation::{Animated, AnimatedState, Goal, Motion, SettleSpring, animated};
use crate::kit_scroller::momentum::momentum_distance;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanesResponse {
    pub taken: bool,
    pub pan_started: bool,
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

/// Where a [`panes`] view's panes lie, and the finger on them: panes side by side, of which the view shows one, or the
/// last ones where they are narrower than it, and which a finger pans between.
///
/// Each pane is as wide as its share of the view's width, from the left. The panes rest with a pane's left edge at the
/// view's left edge, or with the last pane's right edge at the view's right edge where the panes after it are too
/// narrow to fill the view. A finger's sideways pan moves them, one pane either way from the one they rested on, and on
/// letting go they head for the resting place nearest where Apple's formula for projecting a flick would bring them at
/// the finger's speed over its last 54 ms, at most one pane from where the pan began, and rest there sooner the faster
/// the finger moved, on the motion measured of a paged scroll view: a spring that sets off at a share of the finger's
/// speed and a little more for each pixel still to go, never away from the resting place, and stops as it reaches it,
/// so that it never passes it ([`Motion::Settle`]). A touch while they settle holds them where they show. The panes
/// keep their widths, so nothing is laid out again as they move, and their view moves them by their groups' offsets
/// alone.
///
/// It holds the panes' shares, the room they have, the width they are laid out at, how far right of their laid-out
/// place a finger or a settle has moved them, an animated value, the pane they rest on or head for, and the finger on
/// them. Its user makes it in a set-up with [`panes_place`] and hands it to the [`panes`] view, which takes a finger's
/// pan once it is [`View::panned_by_finger`]; the user starts it with [`PanesPlace::rest_in`], tells it the room and
/// which pane to show, and reads where each pane lies.
#[derive(Clone, Copy, Debug)]
pub struct PanesPlace {
    shares: &'static [f64],
    room: Reactive<PanesRoom>,
    width: Reactive<f32>,
    goal: Reactive<Goal>,
    shift: Animated,
    shown: Reactive<usize>,
    touch: Reactive<Option<PaneTouch>>,
}

const SETTLE: SettleSpring = SettleSpring::new(16, 88);
const SHARE_OF_THE_FINGERS_SPEED_KEPT: f64 = 0.63;
const SPEED_FOR_EACH_PIXEL_TO_GO: f64 = 3.5;
const STILL_WITHIN: f64 = 0.1;
const SAME_PLACE_WITHIN: f64 = 0.01;

const fn settling_at(place: f64) -> Goal {
    Goal {
        place,
        motion: Motion::Settle(SETTLE),
    }
}

/// Makes the place of a set of panes of `shares` of the view's width, named `name`, in the current scope: in no room,
/// laid out at no width, resting on the first pane, and still.
#[track_caller]
#[must_use]
pub fn panes_place(name: &'static str, shares: &'static [f64]) -> PanesPlace {
    let goal = Reactive::new("panes goal", settling_at(0.0));
    PanesPlace {
        shares,
        room: Reactive::new(
            "panes room",
            PanesRoom {
                area: Size::new(0.0, 0.0),
                reduce_motion: false,
            },
        ),
        width: Reactive::new("panes width", 0.0),
        goal,
        shift: animated(name, goal, STILL_WITHIN),
        shown: Reactive::new("panes shown", 0),
        touch: Reactive::new("panes touch", None),
    }
}

impl PanesPlace {
    /// The room, sent again whenever it changes. A new width puts the panes at their resting place at once.
    pub fn lay_out(self, room: PanesRoom) {
        let before = self.room.get_untracked_for_kit();
        if before != room {
            self.room.set(room);
        }
        if before.area.width.total_cmp(&room.area.width).is_ne() {
            self.width.set(room.area.width);
            self.jump_to(self.shown());
        }
    }

    /// Puts the panes in `room`, resting on the pane `pane` at once: how a user starts them.
    pub fn rest_in(self, room: PanesRoom, pane: usize) {
        self.room.set(room);
        self.width.set(room.area.width);
        self.jump_to(pane);
    }

    /// Shows the pane `pane`: the panes head for its resting place on the spring, or go there at once with less
    /// motion.
    pub fn show(self, pane: usize) {
        if pane == self.shown() {
            return;
        }
        if self.room.get_untracked_for_kit().reduce_motion {
            self.jump_to(pane);
            return;
        }
        let shift = self.show_and_rest_shift(pane);
        self.head_for(shift);
    }

    /// Puts the panes at the resting place of the pane `pane` at once, with no spring.
    pub fn jump_to(self, pane: usize) {
        let shift = self.show_and_rest_shift(pane);
        self.jump_to_shift(shift);
    }

    /// Whether nothing moves the panes but a finger: they rest, or a finger holds or pans them.
    #[must_use]
    pub fn is_still(self) -> bool {
        !self.shift.is_running() || self.shift.state() == AnimatedState::Held
    }

    /// Where each pane lies now, from the left.
    #[must_use]
    pub fn places(self) -> Vec<PanePlace> {
        let area = self.room.with(|room| room.area);
        let shift = geometry::pixels_from_f64(self.shift());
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

    fn shift(self) -> f64 {
        self.shift.place()
    }

    fn shown(self) -> usize {
        self.shown.get_untracked_for_kit()
    }

    pub(crate) fn holds_a_touch(self) -> bool {
        self.touch.is_live() && self.touch.get_untracked_for_kit().is_some()
    }

    pub(crate) fn holds(self, pointer: host_contract::PointerId) -> bool {
        self.touch_of(pointer).is_some()
    }

    pub(crate) fn leave_to_a_row_s_swipe(self, pointer: host_contract::PointerId) -> bool {
        self.touch_of(pointer)
            .is_some_and(|touch| touch.pan.is_none() && touch.on_the_shown_pane)
    }

    pub(crate) fn let_go_of_unpanned_touch(self, pointer: host_contract::PointerId) -> bool {
        let unpanned = self
            .touch_of(pointer)
            .is_some_and(|touch| touch.pan.is_none());
        if unpanned {
            self.drop_unpanned_touch();
        }
        unpanned
    }

    pub(crate) fn let_go_of_finger(self) -> Option<usize> {
        let touch = self.touch.get_untracked_for_kit()?;
        if touch.pan.is_none() {
            self.drop_unpanned_touch();
            return None;
        }
        self.touch.set(None);
        let shown = self.shown();
        self.shift.let_go(self.shift(), 0.0);
        self.goal.set(settling_at(self.resting_shift(shown)));
        Some(shown)
    }

    fn drop_unpanned_touch(self) {
        self.touch.set(None);
        self.let_go_where_held();
    }

    fn touch_of(self, pointer: host_contract::PointerId) -> Option<PaneTouch> {
        self.touch
            .get_untracked_for_kit()
            .filter(|touch| touch.pointer == pointer)
    }

    fn show_and_rest_shift(self, pane: usize) -> f64 {
        self.shown.set(pane);
        self.touch.set(None);
        self.resting_shift(pane)
    }

    fn jump_to_shift(self, shift: f64) {
        self.goal.set(settling_at(shift));
        self.shift.hold_at(shift);
        self.shift.let_go(shift, 0.0);
    }

    fn head_for(self, place: f64) {
        if self.shift.state() == AnimatedState::Held {
            self.shift.let_go(self.shift.place(), 0.0);
        }
        self.goal.set(settling_at(place));
    }

    pub(crate) fn take_finger(
        self,
        pointer: &PointerEvent,
        may_pan: bool,
        told_at: HostTime,
    ) -> PanesResponse {
        let done_at = pointer.done_at(told_at);
        match pointer.phase {
            PointerPhase::Down if self.touch.get_untracked_for_kit().is_none() => {
                if self.shift.is_running() {
                    self.shift.hold_at(self.shift());
                }
                self.touch.set(Some(PaneTouch::new(
                    pointer.pointer,
                    pointer.position,
                    may_pan,
                    self.shows_the_pane_under(pointer.position.x),
                )));
                PanesResponse::default()
            }
            PointerPhase::Move => self.move_finger(pointer, done_at),
            PointerPhase::Up | PointerPhase::Cancel => self.lift_finger(pointer, done_at),
            _ => PanesResponse::default(),
        }
    }

    fn shows_the_pane_under(self, x: f32) -> bool {
        self.places().get(self.shown()).is_some_and(|pane| {
            let from_its_left = x - pane.shown.origin.x;
            (0.0..pane.shown.size.width).contains(&from_its_left)
        })
    }

    fn let_go_where_held(self) {
        if self.shift.state() == AnimatedState::Held {
            self.shift.let_go(self.shift(), 0.0);
        }
    }

    fn move_finger(self, pointer: &PointerEvent, done_at: HostTime) -> PanesResponse {
        let current = self.shift();
        let reach = self.reach_from(current);
        let Some(mut touch) = self.touch_of(pointer.pointer) else {
            return PanesResponse::default();
        };
        let x = pointer.position.x;
        let pan_started = touch.starts_pan(pointer.position);
        if pan_started {
            touch.pan = Some(PanesPan::new(x, current, reach, done_at));
        }
        let shift = touch.pan.as_mut().map(|pan| pan.follow(x, done_at));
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

    fn lift_finger(self, pointer: &PointerEvent, done_at: HostTime) -> PanesResponse {
        let Some(touch) = self.touch_of(pointer.pointer) else {
            return PanesResponse::default();
        };
        let Some(mut pan) = touch.pan else {
            self.drop_unpanned_touch();
            return PanesResponse::default();
        };
        self.touch.set(None);
        let shift = if pointer.phase == PointerPhase::Up {
            pan.lift(pointer.position.x, done_at)
        } else {
            self.shift()
        };
        let speed = if pointer.phase == PointerPhase::Up && !pan.against_an_end {
            pan.windowed_speed_at_lift(done_at)
        } else {
            0.0
        };
        let resting = self.resting_shifts();
        let goal = goal_after_pan(shift, speed, &pan, &resting);
        let shown = resting
            .iter()
            .position(|place| same_place(*place, goal))
            .unwrap_or_else(|| self.shown());
        self.shown.set(shown);
        self.goal.set(settling_at(goal));
        self.shift.let_go(shift, settle_speed(speed, goal - shift));
        PanesResponse {
            taken: true,
            pan_started: false,
            settled: Some(shown),
        }
    }

    fn resting_shifts(self) -> Vec<f64> {
        (0..self.shares.len())
            .map(|pane| self.resting_shift(pane))
            .collect()
    }

    fn resting_shift(self, pane: usize) -> f64 {
        let area_width = self.width.get_untracked_for_kit();
        let width = f64::from(area_width);
        let lefts = pane_lefts(self.shares, area_width);
        let total = lefts.last().map_or(0.0, |(left, last)| left + last);
        let left = lefts.get(pane).map_or(0.0, |(left, _)| *left);
        (-left).max(width - total).min(0.0)
    }

    fn reach_from(self, current: f64) -> Reach {
        let resting = self.resting_shifts();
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

fn settle_speed(finger_speed: f64, still_to_go: f64) -> f64 {
    SHARE_OF_THE_FINGERS_SPEED_KEPT.mul_add(finger_speed, SPEED_FOR_EACH_PIXEL_TO_GO * still_to_go)
}

fn same_place(one: f64, other: f64) -> bool {
    (one - other).abs() < SAME_PLACE_WITHIN
}

/// One of the panes of a [`panes`] view: its name, which a script and a failing check name it by, and what it shows, a
/// component the app sets up. Its share of the view's width is its place's, in order.
#[derive(Debug)]
pub struct Pane<A> {
    /// Its name.
    pub name: &'static str,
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

/// The panes view: `panes` side by side over the whole of its parent.
///
/// Each pane is as wide as its share of the view's width, the share of `place` in the same order, and holds its view,
/// a component of the app's, in a layer of the kind [`LayerKind::Pane`].
///
/// Each pane is laid out at its place from the view's left edge and moved by its group's offset, the shift of `place`,
/// so that a pan or a settle moves the panes and draws nothing again. The view knows nothing of what its panes hold.
/// Their [`PanesPlace`] moves them to a pane, and the view moves them itself with a finger once it is
/// [`View::panned_by_finger`].
///
/// # Panics
///
/// Where `panes` and the shares of `place` differ in number.
#[must_use]
pub fn panes<A: 'static>(place: PanesPlace, panes: Vec<Pane<A>>) -> View<A> {
    assert_eq!(
        panes.len(),
        place.shares.len(),
        "a panes view has a pane for each of its place's shares"
    );
    let width = place.width;
    let mut left_share = 0.0;
    let children = panes
        .into_iter()
        .zip(place.shares)
        .map(|(pane, &share)| {
            let left = left_share;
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
    let mut view = column(children).named("panes").style(Style::WHOLE_AREA);
    view.panes = Some(PanesParts {
        place,
        finger_pan: None,
    });
    view
}
