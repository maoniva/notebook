use std::rc::Rc;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId};

use crate::animation::{Animated, DragAxis, DragRelease};
use crate::kit_scroller::{PressedMove, pressed_move};
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{Drag, DragStart};

const RELEASE_SPEED_WINDOW: Duration = Duration::from_millis(100);
const SHORTEST_SPAN_WITH_A_SPEED: Duration = Duration::from_millis(12);
const SHORTEST_WAY_WITH_A_SPEED: f64 = 1.0;

/// The drag a press on a handle began, until the pointer lifts.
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
        let waiting = WaitingDrag(DragPress {
            pointer,
            value: drag.value,
            axis: drag.axis,
            least_place: drag.least_place,
            release: Rc::clone(&drag.release),
            pressed_at: point,
            travels: vec![Travel {
                at: time,
                distance: 0.0,
            }],
        });
        match drag.start {
            DragStart::OnPress => Self::Holding(waiting.hold()),
            DragStart::OnceMoved => Self::Waiting(waiting),
        }
    }

    const fn press(&self) -> &DragPress<A> {
        match self {
            Self::Waiting(WaitingDrag(press)) | Self::Holding(HoldingDrag { press, .. }) => press,
        }
    }

    /// The value it holds, or waits to.
    pub const fn value(&self) -> Animated {
        self.press().value
    }

    /// Whether `pointer` is the one that began the drag, the only one it follows.
    pub fn is_followed(&self, pointer: PointerId) -> bool {
        self.press().pointer == pointer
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

#[derive(Clone, Copy)]
struct Travel {
    at: HostTime,
    distance: f64,
}

struct DragPress<A> {
    pointer: PointerId,
    value: Animated,
    axis: DragAxis,
    least_place: f64,
    release: Rc<dyn Fn(DragRelease) -> Option<Sent<A>>>,
    pressed_at: Point,
    travels: Vec<Travel>,
}

impl<A> DragPress<A> {
    fn follow(&mut self, point: Point, time: HostTime) {
        let (distance, _) = self.axis.along_and_across(self.pressed_at, point);
        self.travels.push(Travel {
            at: time,
            distance: f64::from(distance),
        });
        while self.travels.len() > 2 && !is_recent(self.travels[1], time) {
            self.travels.remove(0);
        }
    }

    fn last_travel(&self) -> Travel {
        *self
            .travels
            .last()
            .expect("a drag keeps the travel it began with, or a later one")
    }

    fn travel_to_measure_speed_from(&self) -> Travel {
        let last = self.last_travel();
        let (first, second) = (self.travels[0], self.travels.get(1).copied());
        if is_recent(first, last.at) {
            return first;
        }
        second
            .filter(|second| {
                time_between(*second, last) >= SHORTEST_SPAN_WITH_A_SPEED
                    && (last.distance - second.distance).abs() >= SHORTEST_WAY_WITH_A_SPEED
            })
            .unwrap_or(first)
    }
}

const fn time_between(earlier: Travel, later: Travel) -> Duration {
    later.at.0.saturating_sub(earlier.at.0)
}

fn is_recent(travel: Travel, now: HostTime) -> bool {
    now.0.saturating_sub(travel.at.0) <= RELEASE_SPEED_WINDOW
}

/// A drag that waits for the pointer to go far enough, and leaves its press to the views under the pointer.
pub struct WaitingDrag<A>(DragPress<A>);

impl<A> WaitingDrag<A> {
    /// Follows the pointer to `point` at `time`, and says what its way there makes of the drag.
    pub fn follow(&mut self, point: Point, time: HostTime) -> PressedMove {
        self.0.follow(point, time);
        pressed_move(self.0.axis, self.0.pressed_at, point)
    }

    /// Holds the value where it shows, moved on by as far as the pointer has gone.
    pub fn hold(self) -> HoldingDrag<A> {
        let Self(press) = self;
        let drag = HoldingDrag {
            held_from: press.value.place(),
            press,
        };
        drag.hold_value();
        drag
    }
}

/// A drag that holds its value, and where the value was held first.
pub struct HoldingDrag<A> {
    press: DragPress<A>,
    held_from: f64,
}

impl<A> HoldingDrag<A> {
    /// Sets the value to where it was held first plus how far the pointer at `point` went along the axis, at `time`,
    /// and no lower than its least place.
    pub fn follow(&mut self, point: Point, time: HostTime) {
        self.press.follow(point, time);
        self.hold_value();
    }

    /// Lets the value go where it is held, at the pointer's speed as [`DragRelease::speed`] says, and gives the action
    /// the release sends, if any.
    pub fn release(self) -> Option<Sent<A>> {
        let (last, from) = (
            self.press.last_travel(),
            self.press.travel_to_measure_speed_from(),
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
            .hold_at(self.place_after(self.press.last_travel()));
    }

    fn place_after(&self, travel: Travel) -> f64 {
        (self.held_from + travel.distance).max(self.press.least_place)
    }
}
