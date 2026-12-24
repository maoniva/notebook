use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Size, Vector, opacity_nearest, pixels_from_f64};
use host_contract::{HostState, HostTime};
use reactive_values::Reactive;

use super::placing::{PanelArrangement, PanelHost};
use crate::animation::{Animated, Goal, Motion, animated};
use crate::bar_coming::{BarComing, bar_coming};
use crate::bar_motion::BarMotion;
use crate::fade::FadeTimes;
use crate::theme::Theme;
use crate::view_tree::{DrawContext, GroupNumbers, Leaf};

const RESTS_WITHIN: f64 = 0.1;

/// How a panel comes and goes: how far a floating one has faded in, and how far below its place a sheet is, in pixels.
#[derive(Clone, Copy)]
pub struct PanelMotion {
    coming: BarComing,
    lowered_goal: Reactive<Goal>,
    lowered: Animated,
}

impl PanelMotion {
    /// The motion of a panel not yet shown, made in the current scope.
    pub fn not_yet_shown() -> Self {
        let lowered_goal = Reactive::new_for_kit(
            "panel lowered goal",
            Goal {
                place: 0.0,
                motion: Motion::Spring(Theme::LIGHT.panel_spring),
            },
        );
        let coming = bar_coming("panel come");
        coming.start_afresh();
        Self {
            coming,
            lowered_goal,
            lowered: animated("panel lowered", lowered_goal, RESTS_WITHIN),
        }
    }

    pub const fn come(self) -> Animated {
        self.coming.come()
    }

    pub const fn lowered(self) -> Animated {
        self.lowered
    }

    fn head_for_lowered(self, place: f32, theme: &Theme) {
        self.lowered_goal.set(Goal {
            place: f64::from(place),
            motion: Motion::Spring(theme.panel_spring),
        });
    }

    fn start_coming(self, host: &PanelHost) {
        let fade = host.theme.control_fade;
        match host.arrangement {
            PanelArrangement::Floating { .. } => self.coming.show(true, BarMotion::Fade(fade)),
            PanelArrangement::Sheet { height, .. } => {
                let at_once = FadeTimes {
                    in_millis: 0,
                    ..fade
                };
                self.coming.show(true, BarMotion::Fade(at_once));
                self.head_for_lowered(0.0, &host.theme);
                self.lowered.let_go(f64::from(height), 0.0);
            }
        }
    }

    fn start_going(self, host: &PanelHost) {
        match host.arrangement {
            PanelArrangement::Floating { .. } => {
                self.coming
                    .show(false, BarMotion::Fade(host.theme.control_fade));
            }
            PanelArrangement::Sheet { height, .. } => {
                self.head_for_lowered(height, &host.theme);
                self.lowered.let_go_if_held();
            }
        }
    }
}

/// The group numbers of a panel that has come `come` of the way: a floating one fades, and a sheet has come at once.
pub fn faded(come: f64) -> GroupNumbers {
    GroupNumbers {
        opacity: opacity_nearest(come * 255.0),
        ..GroupNumbers::NONE
    }
}

/// The group numbers of a sheet `lowered` pixels below its place, which its spring never takes above it.
pub fn moved_down(lowered: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(0.0, pixels_from_f64(lowered.max(0.0))),
        ..GroupNumbers::NONE
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PanelStage {
    NotYetShown,
    Open,
    Going,
}

/// A leaf with no size that hands the host's state to a panel's views, and starts the panel coming once it knows the
/// host, and going as the overlay it lies in closes.
pub struct PanelHostFollower {
    host: Reactive<PanelHost>,
    motion: PanelMotion,
    stage: Cell<PanelStage>,
}

impl PanelHostFollower {
    pub const fn new(host: Reactive<PanelHost>, motion: PanelMotion) -> Self {
        Self {
            host,
            motion,
            stage: Cell::new(PanelStage::NotYetShown),
        }
    }
}

impl<A> Leaf<A> for PanelHostFollower {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        let host = PanelHost::of(state);
        self.host.set(host);
        match self.stage.get() {
            PanelStage::NotYetShown => {
                self.motion.start_coming(&host);
                self.stage.set(PanelStage::Open);
            }
            PanelStage::Open => {}
            PanelStage::Going => self.motion.start_going(&host),
        }
    }

    fn close(&self, _: HostTime) {
        self.stage.set(PanelStage::Going);
        self.motion.start_going(&self.host.get_untracked_for_kit());
    }
}
