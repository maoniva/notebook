use geometry::pixels_from_f64;
use host_contract::HostTime;

use crate::{Fade, FadeTimes};

/// How a bar of controls floating over the content, such as a toolbar, comes and goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarMotion {
    /// It fades in and out, at its full size throughout.
    Fade(FadeTimes),
    /// It grows in from a point of its edge and shrinks back into it, fading as it goes, on springs.
    Grow(GrowTimes),
}

/// How a bar grows in and shrinks away: the spring of each, and the size it grows from and shrinks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GrowTimes {
    /// The spring it grows in on.
    pub grow: Spring,
    /// The spring it shrinks away on.
    pub shrink: Spring,
    /// The size it grows from and shrinks to, in hundredths of its whole size.
    pub smallest_percent: u8,
}

/// A spring of mass 1 that starts still and settles at its goal, as Core Animation's are given: how long one
/// swing of it would take undamped, how damped it is, and when it is cut off at its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spring {
    /// How long one swing of it takes undamped, in milliseconds: 2π over the square root of its stiffness.
    pub response_millis: u16,
    /// How damped it is, in hundredths of the damping that would just stop it overshooting.
    pub damping_percent: u8,
    /// When it stops, in milliseconds from its start, and is at its goal from then on.
    pub settle_millis: u16,
}

impl Spring {
    /// How much of the way it has gone `seconds` after it started, and how fast that share grows then, a second.
    pub(crate) fn share_and_pace_after(self, seconds: f64) -> (f64, f64) {
        let millis = seconds * 1000.0;
        let share = self.share_of_the_way_after(millis);
        if millis >= f64::from(self.settle_millis) || millis <= 0.0 {
            return (share, 0.0);
        }
        let natural = std::f64::consts::TAU / (f64::from(self.response_millis) / 1000.0);
        let damping = f64::from(self.damping_percent) / 100.0;
        let decay = damping * natural;
        let swing = natural * damping.mul_add(-damping, 1.0).sqrt();
        let pace = (-decay * seconds).exp() * (swing * seconds).sin() * (decay.mul_add(decay / swing, swing));
        (share, pace)
    }

    fn share_of_the_way_after(self, elapsed_millis: f64) -> f64 {
        if elapsed_millis >= f64::from(self.settle_millis) {
            return 1.0;
        }
        if elapsed_millis <= 0.0 {
            return 0.0;
        }
        let seconds = elapsed_millis / 1000.0;
        let natural = std::f64::consts::TAU / (f64::from(self.response_millis) / 1000.0);
        let damping = f64::from(self.damping_percent) / 100.0;
        let decay = damping * natural;
        let swing = natural * damping.mul_add(-damping, 1.0).sqrt();
        let left = (-decay * seconds).exp()
            * (decay / swing).mul_add((swing * seconds).sin(), (swing * seconds).cos());
        1.0 - left
    }
}

/// How a bar is drawn at a moment as it comes and goes: how opaque, and at what share of its whole size. It starts
/// as a hidden bar is drawn: at no opacity, at its whole size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarLook {
    /// How much of it shows, from 0 for none to 255 for all of it.
    pub opacity: u8,
    /// Its size as a share of its whole size: 1 whole, less while it grows or shrinks, a little more as its
    /// spring overshoots.
    pub scale: f32,
}

/// A bar coming and going by its [`BarMotion`]. It starts hidden.
///
/// Each change of whether it is shown starts from how it looks then: a fade goes back from where it was over its
/// share of the time, as [`Fade`] does, and a spring starts still from the bar's size then and runs its whole time,
/// from nothing once the bar has gone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarAppearance {
    fade: Fade,
    shown: bool,
    grown_at_change: f64,
    changed_at: HostTime,
}

impl Default for BarLook {
    fn default() -> Self {
        Self {
            opacity: 0,
            scale: 1.0,
        }
    }
}

impl BarAppearance {
    /// Starts it coming at `time` when `shown`, and going when not, and says whether that changed anything.
    pub fn show(&mut self, shown: bool, time: HostTime, motion: BarMotion) -> bool {
        if self.shown == shown {
            return false;
        }
        match motion {
            BarMotion::Fade(times) => {
                self.fade.show(shown, time, times);
            }
            BarMotion::Grow(times) => {
                let gone = !self.shown && self.is_still(time, motion);
                self.grown_at_change = if gone { 0.0 } else { self.grown(time, times) };
            }
        }
        self.shown = shown;
        self.changed_at = time;
        true
    }

    /// Whether it is shown, coming or come, rather than going or gone.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown
    }

    /// How it is drawn at `time`.
    #[must_use]
    pub fn look(&self, time: HostTime, motion: BarMotion) -> BarLook {
        match motion {
            BarMotion::Fade(times) => BarLook {
                opacity: self.fade.opacity(time, times),
                scale: 1.0,
            },
            BarMotion::Grow(times) => {
                let grown = self.grown(time, times);
                let smallest = f64::from(times.smallest_percent) / 100.0;
                let opacity = geometry::opacity_nearest(grown * 255.0);
                BarLook {
                    opacity,
                    scale: pixels_from_f64((1.0 - smallest).mul_add(grown, smallest)),
                }
            }
        }
    }

    /// Whether it has stopped changing by `time`: whole while shown, or drawn at no opacity while it goes. A spring
    /// that shrinks it swings past nothing by less than a 255th and back, so once it draws at no opacity it never
    /// shows again before it is shown.
    #[must_use]
    pub fn is_still(&self, time: HostTime, motion: BarMotion) -> bool {
        if self.shown {
            return self.is_whole(time, motion);
        }
        match motion {
            BarMotion::Fade(times) => self.fade.is_still(time, times),
            BarMotion::Grow(_) => self.look(time, motion).opacity == 0,
        }
    }

    /// Whether it is shown and has come wholly: at its whole size and opacity, and still.
    #[must_use]
    pub fn is_whole(&self, time: HostTime, motion: BarMotion) -> bool {
        if !self.shown {
            return false;
        }
        match motion {
            BarMotion::Fade(times) => self.fade.is_still(time, times),
            BarMotion::Grow(times) => {
                elapsed_millis(self.changed_at, time) >= f64::from(times.grow.settle_millis)
            }
        }
    }

    fn grown(&self, time: HostTime, times: GrowTimes) -> f64 {
        let (goal, spring) = if self.shown {
            (1.0, times.grow)
        } else {
            (0.0, times.shrink)
        };
        let moved = spring.share_of_the_way_after(elapsed_millis(self.changed_at, time));
        (self.grown_at_change - goal).mul_add(1.0 - moved, goal)
    }
}

fn elapsed_millis(since: HostTime, time: HostTime) -> f64 {
    time.0.saturating_sub(since.0).as_secs_f64() * 1000.0
}
