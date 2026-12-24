use std::rc::Rc;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId};

use crate::animation::{Animated, DragAxis, DragRelease};
use crate::kit_scroller::{PressedMove, pressed_move};
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{Drag, DragStart};

const RELEASE_SPEED_WINDOW: Duration = Duration::from_millis(100);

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
            travels: vec![(time, 0.0)],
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
            Self::Holding(HoldingDrag { press, .. }) => press.value.let_go_if_held(),
        }
    }
}

struct DragPress<A> {
    pointer: PointerId,
    value: Animated,
    axis: DragAxis,
    least_place: f64,
    release: Rc<dyn Fn(DragRelease) -> Option<Sent<A>>>,
    pressed_at: Point,
    travels: Vec<(HostTime, f64)>,
}

impl<A> DragPress<A> {
    fn follow(&mut self, point: Point, time: HostTime) -> f64 {
        let travel = along(self.axis, point) - along(self.axis, self.pressed_at);
        self.travels.push((time, travel));
        while self.travels.len() > 2
            && time.0.saturating_sub(self.travels[0].0.0) > RELEASE_SPEED_WINDOW
        {
            self.travels.remove(0);
        }
        travel
    }
}

/// A drag that waits for the pointer to go far enough, and leaves its press to the views under the pointer.
pub struct WaitingDrag<A>(DragPress<A>);

impl<A> WaitingDrag<A> {
    /// Follows the pointer to `point` at `time`, and says what its way there makes of the drag.
    pub fn follow(&mut self, point: Point, time: HostTime) -> PressedMove {
        self.0.follow(point, time);
        pressed_move(self.0.axis, self.0.pressed_at, point)
    }

    /// Holds the value where it shows.
    pub fn hold(self) -> HoldingDrag<A> {
        let Self(press) = self;
        let held_from = press.value.place();
        press.value.hold_at(held_from);
        HoldingDrag { press, held_from }
    }
}

/// A drag that holds its value: where the value was held first, and how far the pointer had gone at each of its moves
/// of the last 100 ms, and at its last two however old, for the value's speed at the release.
pub struct HoldingDrag<A> {
    press: DragPress<A>,
    held_from: f64,
}

impl<A> HoldingDrag<A> {
    /// Sets the value to where it was held first plus how far the pointer at `point` went along the axis, at `time`,
    /// and no lower than its least place, and gives that place.
    pub fn move_to(&mut self, point: Point, time: HostTime) -> f64 {
        let travel = self.press.follow(point, time);
        let place = self.place_after(travel);
        self.press.value.hold_at(place);
        place
    }

    /// Lets the value go where the pointer at `point` leaves it at `time`, at the pointer's speed over the moves of the
    /// last 100 ms, or since the last one when it is older, and gives the action the release sends, if any. A pointer
    /// that rested before those moves is no slower for it.
    pub fn release(mut self, point: Point, time: HostTime) -> Option<Sent<A>> {
        let place = self.move_to(point, time);
        let (first_at, first_travel) = self.press.travels[0];
        let seconds = time.0.saturating_sub(first_at.0).as_secs_f64();
        let speed = if seconds > 0.0 {
            (place - self.place_after(first_travel)) / seconds
        } else {
            0.0
        };
        self.press.value.let_go(place, speed);
        (self.press.release)(DragRelease { place, speed })
    }

    fn place_after(&self, travel: f64) -> f64 {
        (self.held_from + travel).max(self.press.least_place)
    }
}

fn along(axis: DragAxis, point: Point) -> f64 {
    match axis {
        DragAxis::X => f64::from(point.x),
        DragAxis::Y => f64::from(point.y),
    }
}
