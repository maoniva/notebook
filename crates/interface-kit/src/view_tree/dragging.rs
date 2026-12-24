use std::rc::Rc;
use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId};

use crate::animation::{Animated, DragAxis, DragRelease};
use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{Drag, DragStart};

const RELEASE_SPEED_WINDOW: Duration = Duration::from_millis(100);

/// What a move of the pointer makes of a drag that waits for it to go far enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitingDragMove {
    /// It has not gone far enough either way: the drag goes on waiting.
    TooShort,
    /// It went along the drag's axis: the drag may hold its value.
    Along,
    /// It went across the drag's axis: the drag is given up.
    Across,
}

/// A press on a handle for a drag: the value it holds or waits to hold, where the pointer went down and where the value
/// was held first, and how far the pointer had moved at its last moves, back to the last one at least 100 ms old, for
/// the value's speed at the release.
pub struct Dragging<A> {
    pointer: PointerId,
    value: Animated,
    axis: DragAxis,
    least_place: f64,
    release: Rc<dyn Fn(DragRelease) -> Option<Sent<A>>>,
    pressed_at: Point,
    held_from: Option<f64>,
    moves: Vec<(HostTime, f64)>,
}

impl<A> Dragging<A> {
    /// The drag that a press of `pointer` at `point` at `time` begins, which holds `drag`'s value where it shows, or
    /// waits to.
    pub fn start(drag: &Drag<A>, pointer: PointerId, point: Point, time: HostTime) -> Self {
        let mut dragging = Self {
            pointer,
            value: drag.value,
            axis: drag.axis,
            least_place: drag.least_place,
            release: Rc::clone(&drag.release),
            pressed_at: point,
            held_from: None,
            moves: vec![(time, 0.0)],
        };
        if drag.start == DragStart::OnPress {
            dragging.hold();
        }
        dragging
    }

    /// Holds the value where it shows.
    pub fn hold(&mut self) {
        let place = self.value.place();
        self.held_from = Some(place);
        self.value.hold_at(place);
    }

    /// Whether it still waits for the pointer to go far enough to hold its value.
    pub const fn is_waiting(&self) -> bool {
        self.held_from.is_none()
    }

    /// Follows the pointer to `point` at `time` while the drag waits, and says what the move makes of it.
    pub fn follow_while_waiting(&mut self, point: Point, time: HostTime) -> WaitingDragMove {
        self.note_move(point, time);
        let (right, down) = (
            (point.x - self.pressed_at.x).abs(),
            (point.y - self.pressed_at.y).abs(),
        );
        let (along, across) = match self.axis {
            DragAxis::X => (right, down),
            DragAxis::Y => (down, right),
        };
        if along.max(across) < FINGER_DRAG_DISTANCE {
            WaitingDragMove::TooShort
        } else if along > across {
            WaitingDragMove::Along
        } else {
            WaitingDragMove::Across
        }
    }

    /// Sets the value it holds to where it was held first plus how far the pointer at `point` moved along the axis, at
    /// `time`, and no lower than its least place.
    pub fn move_to(&mut self, point: Point, time: HostTime) {
        self.note_move(point, time);
        self.value.hold_at(self.last_place());
    }

    /// The value it holds, or waits to.
    pub const fn value(&self) -> Animated {
        self.value
    }

    /// Whether `pointer` is the one that began the drag, the only one it follows.
    pub fn is_followed(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }

    /// Lets the value go where it was last held, still, toward the goal it has, as when the platform takes the pointer
    /// away or the handle is gone: the drag is dropped, and no release is sent. A drag that waits lets nothing go.
    pub fn cancel(self) {
        if !self.is_waiting() {
            self.value.let_go_if_held();
        }
    }

    /// Lets the value go where the pointer at `point` leaves it at `time`, at the pointer's speed, and gives the action
    /// the release sends, if any.
    pub fn release(mut self, point: Point, time: HostTime) -> Option<Sent<A>> {
        self.move_to(point, time);
        let (first_at, first_moved) = self.moves[0];
        let place = self.last_place();
        let seconds = time.0.saturating_sub(first_at.0).as_secs_f64();
        let speed = if seconds > 0.0 {
            (place - self.place_moved(first_moved)) / seconds
        } else {
            0.0
        };
        self.value.let_go(place, speed);
        (self.release)(DragRelease { place, speed })
    }

    fn note_move(&mut self, point: Point, time: HostTime) {
        let moved = along(self.axis, point) - along(self.axis, self.pressed_at);
        self.moves.push((time, moved));
        while self.moves.len() > 2
            && time.0.saturating_sub(self.moves[1].0.0) >= RELEASE_SPEED_WINDOW
        {
            self.moves.remove(0);
        }
    }

    fn last_place(&self) -> f64 {
        let (_, moved) = *self
            .moves
            .last()
            .expect("a drag keeps the move it began with, or a later one");
        self.place_moved(moved)
    }

    fn place_moved(&self, moved: f64) -> f64 {
        let held_from = self
            .held_from
            .expect("a drag that waits has no place for its value");
        (held_from + moved).max(self.least_place)
    }
}

fn along(axis: DragAxis, point: Point) -> f64 {
    match axis {
        DragAxis::X => f64::from(point.x),
        DragAxis::Y => f64::from(point.y),
    }
}
