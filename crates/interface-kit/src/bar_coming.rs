use geometry::{Point, Scaling, Turn, Vector, pixels_from_f64};
use reactive_values::Reactive;

use crate::animation::{Animated, Goal, Motion, animated};
use crate::bar_motion::{BarLook, BarMotion, Spring};
use crate::eased::Ease;
use crate::easing::Easing;
use crate::view_tree::GroupNumbers;

const GONE: Goal = Goal {
    place: 0.0,
    motion: Motion::Paced(Ease {
        millis: 0,
        easing: Easing::Linear,
    }),
};

const RESTS_WITHIN: f64 = 1e-6;

/// How a bar of controls floating over the content, such as a toolbar, comes and goes, as an animated value: how much
/// of the way it has come, from 0 for gone to 1 for come wholly, which an animation view turns into its group's
/// opacity and scaling.
///
/// It is made in a set-up, and its user shows and hides it by a [`BarMotion`]: a fade moves it at the fade's pace from
/// where it is, and a grow on a spring that starts still from where it is, as [`crate::BarAppearance`] does.
#[derive(Clone, Copy, Debug)]
pub struct BarComing {
    goal: Reactive<Goal>,
    come: Animated,
}

/// Makes a bar's coming and going, named `name`, in the current scope: gone, and still.
#[track_caller]
#[must_use]
pub fn bar_coming(name: &'static str) -> BarComing {
    let goal = Reactive::new("bar coming goal", GONE);
    BarComing {
        goal,
        come: animated(name, goal, RESTS_WITHIN),
    }
}

impl BarComing {
    /// Starts it coming when `shown`, and going when not, by `motion`, from where it is, and says whether that
    /// changed anything.
    pub fn show(self, shown: bool, motion: BarMotion) -> bool {
        if self.is_shown() == shown {
            return false;
        }
        let place = if shown { 1.0 } else { 0.0 };
        self.goal.set(Goal {
            place,
            motion: motion_for(shown, motion),
        });
        true
    }

    /// Puts it where a gone bar is at once, hidden and still, so that it comes afresh when next shown.
    pub fn start_afresh(self) {
        self.goal.set(GONE);
        self.come.hold_at(0.0);
        self.come.let_go(0.0, 0.0);
    }

    /// Whether it is shown, coming or come, rather than going or gone.
    #[must_use]
    pub fn is_shown(self) -> bool {
        self.goal.get_untracked_for_kit().place > 0.0
    }

    /// How it is drawn in this frame.
    #[must_use]
    pub fn look(self, motion: BarMotion) -> BarLook {
        bar_look(self.come.place(), motion)
    }

    /// Whether it is shown and has come wholly: at its whole size and opacity, and still.
    #[must_use]
    pub fn is_whole(self) -> bool {
        self.is_shown() && !self.come.is_running()
    }

    /// The animated value of how much of the way it has come, for an animation view to read.
    #[must_use]
    pub const fn come(self) -> Animated {
        self.come
    }
}

fn motion_for(shown: bool, motion: BarMotion) -> Motion {
    match motion {
        BarMotion::Fade(times) => Motion::Paced(if shown {
            Ease {
                millis: times.in_millis,
                easing: Easing::Linear,
            }
        } else {
            Ease {
                millis: times.out_millis,
                easing: times.out_easing,
            }
        }),
        BarMotion::Grow(times) => Motion::SpringFromRest(if shown {
            times.grow
        } else {
            cut_once_drawn_at_no_opacity(times.shrink)
        }),
    }
}

/// The spring `shrink` cut off at the first millisecond from which a bar shrinking away on it from its whole size
/// draws at no opacity, which is when a gone bar is still: past it the spring swings past nothing by less than a 255th
/// and back, which never shows.
fn cut_once_drawn_at_no_opacity(shrink: Spring) -> Spring {
    let drawn_at = |millis: u16| {
        let (moved, _) = shrink.share_and_pace_after(f64::from(millis) / 1000.0);
        geometry::opacity_nearest((1.0 - moved) * 255.0) > 0
    };
    let last_drawn = (0..shrink.settle_millis)
        .rev()
        .find(|&millis| drawn_at(millis));
    Spring {
        settle_millis: last_drawn.map_or(0, |millis| millis + 1),
        ..shrink
    }
}

/// How a bar is drawn `come` of the way through its coming, by `motion`: as opaque as its share, and for a grow at
/// that share of the way from its smallest size to its whole size.
#[must_use]
pub fn bar_look(come: f64, motion: BarMotion) -> BarLook {
    let opacity = geometry::opacity_nearest(come * 255.0);
    match motion {
        BarMotion::Fade(_) => BarLook {
            opacity,
            scale: 1.0,
        },
        BarMotion::Grow(times) => {
            let smallest = f64::from(times.smallest_percent) / 100.0;
            BarLook {
                opacity,
                scale: pixels_from_f64((1.0 - smallest).mul_add(come, smallest)),
            }
        }
    }
}

/// The group numbers of a bar `come` of the way through its coming by `motion`, growing from `grows_from`, in the
/// coordinates of the animation view that holds it.
#[must_use]
pub fn bar_group_numbers(come: f64, motion: BarMotion, grows_from: Point) -> GroupNumbers {
    let look = bar_look(come, motion);
    GroupNumbers {
        offset: Vector::new(0.0, 0.0),
        scaling: Scaling::new(grows_from, look.scale),
        turn: Turn::NONE,
        opacity: look.opacity,
    }
}
