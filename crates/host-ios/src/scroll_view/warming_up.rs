use host_apple::MainThreadWake;
use host_contract::ScrollerMotion;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostScrollView, Running};
use crate::scroll_view_activity::ScrollViewActivity;

impl HostScrollView {
    pub(super) fn warm_up_step_wake(&self) -> MainThreadWake {
        let scroll_view = Weak::new(self);
        MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.take_warm_up_step();
            }
        })
    }

    /// Notes a frame presented in the layout pass that just ended, and wakes the main thread for a warm-up step
    /// when the scroll view is idle, so that the step runs in a pass of the run loop of its own, after the commit.
    pub(super) fn after_lay_out_pass(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        if running.drawing.frame_presented() {
            running.warm_up.frame_presented();
        }
        if self.steps_now(&running)
            && let Some(warm_up_step) = self.ivars().warm_up_step.get()
        {
            warm_up_step.wake();
        }
    }

    fn steps_now(&self, running: &Running) -> bool {
        running.host.as_ref().is_some_and(|host| {
            let activity = ScrollViewActivity {
                host_wants_layout: host.wants_layout(),
                host_wants_frame: host.wants_frame(),
                frame_owed: running.drawing.frame_owed(),
                frames_held_back: running.drawing.holds_frames_back(),
                scroll_view_moving: self.motion() != ScrollerMotion::Settled,
            };
            running.warm_up.steps_now(activity.app_activity())
        })
    }

    fn take_warm_up_step(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        if !self.steps_now(&running) {
            return;
        }
        let Running {
            host: Some(host),
            drawing,
            warm_up,
            timing,
            ..
        } = &mut *running
        else {
            return;
        };
        let frame_log = timing.frame_log.as_ref();
        match host.warm_up_display_list(warm_up) {
            Some((number, display_list)) => {
                let drawn =
                    drawing.warm_up(&display_list, host.state().area.scale, host.frame_size());
                if let (Some(frame_log), Some(drawn)) = (frame_log, drawn) {
                    frame_log.warm_up_drawn(
                        number,
                        drawn.map_err(|not_presented| not_presented.reason()),
                        None,
                    );
                }
            }
            None => {
                if let Some(frame_log) = frame_log {
                    frame_log.happening("warm-up ended", "");
                }
            }
        }
        if warm_up.has_step_waiting()
            && let Some(warm_up_step) = self.ivars().warm_up_step.get()
        {
            warm_up_step.wake();
        }
    }
}
