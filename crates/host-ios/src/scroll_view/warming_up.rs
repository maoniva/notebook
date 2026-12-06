use host_apple::MainThreadWake;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostScrollView, Running};
use crate::scroll_view_activity::ScrollViewActivity;

impl HostScrollView {
    pub(super) fn take_warm_up_steps_when_idle(&self) {
        let scroll_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.take_warm_up_step();
            }
        });
        let _ = self.ivars().warm_up_step.set(wake);
    }

    pub(super) fn note_frame_and_wake_for_warm_up_step(&self) {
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
                frame_or_layout_wanted: host.wants_layout() || host.wants_frame(),
                frame_owed: running.drawing.frame_owed(),
                frames_held_back: running.drawing.holds_frames_back(),
                motion: self.motion(),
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
