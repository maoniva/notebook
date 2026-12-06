use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerId};

use crate::animation::{Animated, Axis, Release};
use crate::view_tree::view::Drag;

const RELEASE_SPEED_WINDOW: Duration = Duration::from_millis(100);

/// A drag in progress: the value it holds, where the pointer and the value were when it began, and the value's places
/// over the last moves, for its speed at the release.
pub struct Dragging<A> {
    pointer: PointerId,
    value: Animated,
    axis: Axis,
    release: fn(Release) -> A,
    pointer_from: f64,
    place_from: f64,
    places: Vec<(HostTime, f64)>,
}

impl<A> Dragging<A> {
    /// Holds `drag`'s value where it shows, as a press of `pointer` at `point` at `time` begins the drag.
    pub fn start(drag: &Drag<A>, pointer: PointerId, point: Point, time: HostTime) -> Self {
        let place = drag.value.place();
        drag.value.hold_at(place);
        Self {
            pointer,
            value: drag.value,
            axis: drag.axis,
            release: drag.release,
            pointer_from: along(drag.axis, point),
            place_from: place,
            places: vec![(time, place)],
        }
    }

    /// Sets the value to where it was held plus how far the pointer at `point` moved along the axis, at `time`.
    pub fn move_to(&mut self, point: Point, time: HostTime) {
        let place = self.place_from + along(self.axis, point) - self.pointer_from;
        self.places
            .retain(|(at, _)| time.0.saturating_sub(at.0) <= RELEASE_SPEED_WINDOW);
        self.places.push((time, place));
        self.value.hold_at(place);
    }

    /// Whether `pointer` is the one that began the drag, the only one it follows.
    pub fn is_followed(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }

    /// Lets the value go where it was last held, still, as when the platform takes the pointer away, and gives the
    /// action the release sends.
    pub fn cancel(self) -> A {
        let (_, place) = self.places[self.places.len() - 1];
        self.value.let_go(place, 0.0);
        (self.release)(Release { place, speed: 0.0 })
    }

    /// Lets the value go where the pointer at `point` leaves it at `time`, at the pointer's speed, and gives the action
    /// the release sends.
    pub fn release(mut self, point: Point, time: HostTime) -> A {
        self.move_to(point, time);
        let (first_at, first_place) = self.places[0];
        let (last_at, place) = self.places[self.places.len() - 1];
        let seconds = last_at.0.saturating_sub(first_at.0).as_secs_f64();
        let speed = if seconds > 0.0 {
            (place - first_place) / seconds
        } else {
            0.0
        };
        self.value.let_go(place, speed);
        (self.release)(Release { place, speed })
    }
}

fn along(axis: Axis, point: Point) -> f64 {
    match axis {
        Axis::X => f64::from(point.x),
        Axis::Y => f64::from(point.y),
    }
}
