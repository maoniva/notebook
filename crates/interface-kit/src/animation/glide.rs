use geometry::{Point, Vector};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::animation::animated::{Animated, AnimatedState, animated};
use crate::animation::motion::{Goal, Motion};

/// How near its laid-out place a gliding view rests, in pixels.
const GLIDE_RESTS_WITHIN: f64 = 0.01;

/// What a view that glides to where layout puts it keeps: that place, as a value of its own, and an animated value for
/// each of its coordinates that follows it.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    laid_out: Reactive<Point>,
    x: Animated,
    y: Animated,
}

impl Glide {
    /// A glide by `motion`, made in the current scope.
    pub fn new(motion: Motion) -> Self {
        let laid_out = Reactive::new_for_kit("glide laid-out place", Point::new(0.0, 0.0));
        let x_goal = derived_for_kit("glide goal across", move || Goal {
            place: f64::from(laid_out.get().x),
            motion,
        });
        let y_goal = derived_for_kit("glide goal down", move || Goal {
            place: f64::from(laid_out.get().y),
            motion,
        });
        Self {
            laid_out,
            x: animated("glide across", x_goal, GLIDE_RESTS_WITHIN),
            y: animated("glide down", y_goal, GLIDE_RESTS_WITHIN),
        }
    }

    /// Keeps where layout put the view in its parent, which its animated values follow.
    pub fn lay_out_at(self, place: Point) {
        self.laid_out.set(place);
    }

    /// How far the view's group is moved from where layout put it: from where it was toward there.
    pub fn offset(self) -> Vector {
        let laid_out = self.laid_out.get();
        Vector::new(
            narrow(self.x.place()) - laid_out.x,
            narrow(self.y.place()) - laid_out.y,
        )
    }

    /// Its two animated values.
    pub const fn values(self) -> [Animated; 2] {
        [self.x, self.y]
    }

    /// Whether it moves.
    pub fn is_gliding(self) -> bool {
        self.values()
            .iter()
            .any(|value| value.state() != AnimatedState::Still)
    }
}

fn narrow(place: f64) -> f32 {
    geometry::pixels_from_f64(place)
}
