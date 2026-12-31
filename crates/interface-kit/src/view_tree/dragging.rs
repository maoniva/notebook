use std::rc::Rc;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId, ScrollerName};

use crate::animation::{Animated, DragAxis, DragRelease};
use crate::kit_scroller::{PressedMove, pressed_move};
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{Drag, DragStart};

const RELEASE_SPEED_WINDOW: Duration = Duration::from_millis(100);
const SHORTEST_SPAN_WITH_A_SPEED: Duration = Duration::from_millis(12);
const SHORTEST_DISTANCE_WITH_A_SPEED: f64 = 1.0;

/// The drag a press on a handle began, until the pointer lifts, or a pull of a host's scroller, until it is let go.
pub enum BegunDrag<A> {
    /// It waits for the pointer to go far enough along its axis, and holds nothing yet.
    Waiting(WaitingDrag<A>),
    /// It holds its value.
    Holding(HoldingDrag<A>),
}

impl<A> BegunDrag<A> {
    /// The drag that a press of `pointer` at `point` at `time` begins, which holds `drag`'s value where it shows, or
    /// waits to.
    pub fn start(drag: &Drag<A>, pointer: PointerId, point: Point, time: HostTime) -> Self {
        let press = DragPress::new(
            drag,
            DragFollows::Pointer {
                pointer,
                pressed_at: point,
            },
            0.0,
            time,
        );
        let waiting = WaitingDrag {
            press,
            pressed_at: point,
            is_pull: drag.start.is_pull(),
        };
        match drag.start {
            DragStart::OnPress => Self::Holding(waiting.hold()),
            DragStart::OnceMoved | DragStart::OncePulledFromStart => Self::Waiting(waiting),
        }
    }

    const fn press(&self) -> &DragPress<A> {
        match self {
            Self::Waiting(WaitingDrag { press, .. }) | Self::Holding(HoldingDrag { press, .. }) => {
                press
            }
        }
    }

    /// The value it holds, or waits to.
    pub const fn value(&self) -> Animated {
        self.press().value
    }

    /// Whether `pointer` is the one that began the drag, the only one it follows.
    pub fn is_followed(&self, pointer: PointerId) -> bool {
        matches!(self.press().follows, DragFollows::Pointer { pointer: followed, .. } if followed == pointer)
    }

    /// Whether it holds its value for `pointer`.
    pub fn is_held_by(&self, pointer: PointerId) -> bool {
        matches!(self, Self::Holding(_)) && self.is_followed(pointer)
    }

    /// Whether a pull of the host's scroller `scroller` began the drag.
    pub fn is_pull_of(&self, scroller: ScrollerName) -> bool {
        self.press().follows == DragFollows::HostScroller(scroller)
    }

    /// Lets the value go where it was last held, still, toward the goal it has, as when the platform takes the pointer
    /// away or the handle is gone: the drag is dropped, and no release is sent. A drag that waits lets nothing go.
    pub fn cancel(self) {
        match self {
            Self::Waiting(_) => {}
            Self::Holding(drag) => drag.cancel(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum DragFollows {
    Pointer {
        pointer: PointerId,
        pressed_at: Point,
    },
    HostScroller(ScrollerName),
}

#[derive(Clone, Copy)]
struct Travel {
    at: HostTime,
    distance: f64,
}

struct Travels {
    first: Travel,
    later: Vec<Travel>,
}

impl Travels {
    fn follow(&mut self, travel: Travel) {
        self.later.push(travel);
        while self.later.len() > 1 && !is_recent(self.later[0], travel.at) {
            self.first = self.later.remove(0);
        }
    }

    fn last(&self) -> Travel {
        self.later.last().copied().unwrap_or(self.first)
    }

    fn to_measure_speed_from(&self) -> Travel {
        let last = self.last();
        if is_recent(self.first, last.at) {
            return self.first;
        }
        (self.later.first().copied())
            .filter(|recent| {
                time_between(*recent, last) >= SHORTEST_SPAN_WITH_A_SPEED
                    && (last.distance - recent.distance).abs() >= SHORTEST_DISTANCE_WITH_A_SPEED
            })
            .unwrap_or(self.first)
    }
}

const fn time_between(earlier: Travel, later: Travel) -> Duration {
    later.at.0.saturating_sub(earlier.at.0)
}

fn is_recent(travel: Travel, now: HostTime) -> bool {
    let now = Travel { at: now, ..travel };
    time_between(travel, now) <= RELEASE_SPEED_WINDOW
}

struct DragPress<A> {
    follows: DragFollows,
    value: Animated,
    axis: DragAxis,
    least_place: f64,
    release: Rc<dyn Fn(DragRelease) -> Option<Sent<A>>>,
    travels: Travels,
}

impl<A> DragPress<A> {
    fn new(drag: &Drag<A>, follows: DragFollows, distance: f64, time: HostTime) -> Self {
        Self {
            follows,
            value: drag.value,
            axis: drag.axis,
            least_place: drag.least_place,
            release: Rc::clone(&drag.release),
            travels: Travels {
                first: Travel { at: time, distance },
                later: Vec::new(),
            },
        }
    }

    fn follow(&mut self, distance: f64, time: HostTime) {
        self.travels.follow(Travel { at: time, distance });
    }

    fn hold(self) -> HoldingDrag<A> {
        let drag = HoldingDrag {
            held_from: self.value.place(),
            press: self,
        };
        drag.hold_value();
        drag
    }
}

/// What the way a waiting drag's pointer went makes of the drag.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WaitingDragMove {
    /// It has not gone far enough yet, so the drag waits on.
    WaitsOn,
    /// It went along the drag's axis, so the drag holds its value now.
    Holds,
    /// It went another way, so the drag is dropped.
    IsGivenUp,
}

/// A drag that waits for the pointer to go far enough, and leaves its press to the views under the pointer.
pub struct WaitingDrag<A> {
    press: DragPress<A>,
    pressed_at: Point,
    is_pull: bool,
}

impl<A> WaitingDrag<A> {
    /// Follows the pointer to `point` at `time`, and says what its way there makes of the drag.
    pub fn follow(&mut self, point: Point, time: HostTime) -> WaitingDragMove {
        let axis = self.press.axis;
        let distance = distance_along(axis, self.pressed_at, point);
        self.press.follow(distance, time);
        match pressed_move(axis, self.pressed_at, point) {
            PressedMove::TooShort => WaitingDragMove::WaitsOn,
            PressedMove::Along if self.is_pull && distance < 0.0 => WaitingDragMove::IsGivenUp,
            PressedMove::Along => WaitingDragMove::Holds,
            PressedMove::Across => WaitingDragMove::IsGivenUp,
        }
    }

    /// Holds the value where it shows, moved on by as far as the pointer has gone.
    pub fn hold(self) -> HoldingDrag<A> {
        self.press.hold()
    }
}

fn distance_along(axis: DragAxis, from: Point, to: Point) -> f64 {
    f64::from(axis.along_and_across(from, to).0)
}

/// A drag that holds its value, and where the value was held first.
pub struct HoldingDrag<A> {
    press: DragPress<A>,
    held_from: f64,
}

impl<A> HoldingDrag<A> {
    /// The drag that a pull of the host's scroller `scroller` begins, which holds `drag`'s value where it shows, moved
    /// on by `distance`, how far the scroller is pulled at `time`.
    pub fn of_pull(drag: &Drag<A>, scroller: ScrollerName, distance: f64, time: HostTime) -> Self {
        DragPress::new(drag, DragFollows::HostScroller(scroller), distance, time).hold()
    }

    /// Sets the value to where it was held first plus how far the pointer at `point` went along the axis, at `time`,
    /// and no lower than its least place.
    pub fn follow(&mut self, point: Point, time: HostTime) {
        if let DragFollows::Pointer { pressed_at, .. } = self.press.follows {
            self.follow_distance(distance_along(self.press.axis, pressed_at, point), time);
        }
    }

    /// Sets the value to where it was held first plus `distance`, how far a scroller is pulled at `time`, and no lower
    /// than its least place.
    pub fn follow_distance(&mut self, distance: f64, time: HostTime) {
        self.press.follow(distance, time);
        self.hold_value();
    }

    /// Follows a pull to where the scroller was let go, `distance` from where the pull began at `time`. A scroller
    /// already on its way back was let go where it was last.
    pub fn follow_to_letting_go(&mut self, distance: f64, time: HostTime) {
        self.follow_distance(distance.max(self.press.travels.last().distance), time);
    }

    /// Lets the value go where it is held, at the pointer's or the scroller's speed as [`DragRelease::speed`] says,
    /// and gives the action the release sends, if any.
    pub fn release(self) -> Option<Sent<A>> {
        let (last, from) = (
            self.press.travels.last(),
            self.press.travels.to_measure_speed_from(),
        );
        let place = self.place_after(last);
        let seconds = time_between(from, last).as_secs_f64();
        let speed = if seconds > 0.0 {
            (place - self.place_after(from)) / seconds
        } else {
            0.0
        };
        self.press.value.let_go(place, speed);
        (self.press.release)(DragRelease { place, speed })
    }

    /// Lets the value go where it is held, still, toward the goal it has, and sends nothing.
    pub fn cancel(self) {
        self.press.value.let_go_if_held();
    }

    fn hold_value(&self) {
        self.press
            .value
            .hold_at(self.place_after(self.press.travels.last()));
    }

    fn place_after(&self, travel: Travel) -> f64 {
        (self.held_from + travel.distance).max(self.press.least_place)
    }
}
