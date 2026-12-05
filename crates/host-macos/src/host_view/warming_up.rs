use host_apple::MainThreadWake;
use host_shared::AppActivity;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostContentView, Running};

const NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN: bool = false;

impl HostContentView {
    pub(super) fn warm_up_step_wake(&self) -> MainThreadWake {
        let content_view = Weak::new(self);
        MainThreadWake::new(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.take_warm_up_step();
            }
        })
    }

    pub(super) fn after_lay_out_pass(&self, running: &mut Running, presented: bool) {
        if presented {
            running.warm_up.frame_presented();
        }
        let idle = running.host.as_ref().is_some_and(|host| {
            running.warm_up.steps_now(AppActivity {
                frame_or_layout_wanted: host.wants_layout() || host.wants_frame(),
                wake_due: NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN,
            })
        });
        if idle && let Some(warm_up_step) = self.ivars().warm_up_step.get() {
            warm_up_step.wake();
        }
    }

    fn take_warm_up_step(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        let Running {
            host: Some(host),
            views,
            warm_up,
            timing,
            ..
        } = &mut *running
        else {
            return;
        };
        let app = AppActivity {
            frame_or_layout_wanted: host.wants_layout() || host.wants_frame(),
            wake_due: NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN,
        };
        if !warm_up.steps_now(app) {
            return;
        }
        let frame_log = timing.frame_log.as_ref();
        match host.warm_up_display_list(warm_up) {
            Some((number, display_list)) => {
                let drawn = views.drawing.warm_up(
                    &display_list,
                    host.state().area.scale,
                    host.frame_size(),
                );
                if let Some(frame_log) = frame_log {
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
