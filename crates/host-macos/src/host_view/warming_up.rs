use host_apple::MainThreadWake;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostContentView, Running};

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
        let idle = running
            .host
            .as_ref()
            .is_some_and(|host| !host.wants_layout() && !host.wants_frame());
        if idle
            && running.warm_up.has_step_waiting()
            && let Some(warm_up_step) = self.ivars().warm_up_step.get()
        {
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
        if host.wants_layout() || host.wants_frame() {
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
                    let details = drawn.map_or_else(
                        |not_presented| not_presented.reason(),
                        |took| format!("ms={:.3}", took.as_secs_f64() * 1000.0),
                    );
                    frame_log.happening("warm-up drawn", &format!("number={number} {details}"));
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
