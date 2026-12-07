use host_apple::MainThreadWake;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::child_scroll_views::UiKitChildScrollViews;
use super::{HostScrollView, Running};
use crate::scroll_view_activity::{ScrollViewActivity, ScrollViewMotion};

impl HostScrollView {
    pub(super) fn install_warm_up_step_wake(&self) {
        let scroll_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.take_warm_up_step();
            }
        });
        let _ = self.ivars().warm_up_step.set(wake);
    }

    fn wake_warm_up_step(&self) {
        if let Some(warm_up_step) = self.ivars().warm_up_step.get() {
            warm_up_step.wake();
        }
    }

    pub(super) fn after_lay_out_pass(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        if running.drawing.has_app_frame_on_screen() {
            running.warm_up.frame_presented();
        }
        if self.takes_warm_up_step_now(&running) {
            self.wake_warm_up_step();
        }
    }

    fn takes_warm_up_step_now(&self, running: &Running) -> bool {
        running.host.as_ref().is_some_and(|host| {
            let activity = ScrollViewActivity {
                frame_or_layout_wanted: host.wants_layout() || host.wants_frame(),
                frame_owed: running.drawing.frame_owed(),
                frames_held_back: running.drawing.holds_frames_back(),
                motion: ScrollViewMotion {
                    scroll_view: self.motion(),
                    child_held_or_moving: self.ivars().children.borrow().any_held_or_moving(),
                    toolbar_holds_finger: self.toolbar_holds_finger(),
                },
            };
            running.warm_up.steps_now(activity.app_activity())
        })
    }

    fn take_warm_up_step(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        if !self.takes_warm_up_step_now(&running) {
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
        let (scale, size) = (host.state().area.scale, host.frame_size());
        let wake = self.ivars().warm_up_step.get().copied();
        let readied = move || {
            if let Some(wake) = wake {
                wake.wake();
            }
        };
        let Some(step) =
            drawing.warm_up_step(|| host.warm_up_display_list(warm_up), scale, size, readied)
        else {
            let next_view = host.warm_up_display_list(warm_up);
            if let Some(frame_log) = frame_log {
                match next_view {
                    Some((number, _)) => {
                        frame_log.warm_up_drawn(number, Err("reason=no_renderer".to_owned()), None);
                    }
                    None => frame_log.happening("warm-up ended", ""),
                }
            }
            if warm_up.has_step_waiting() {
                self.wake_warm_up_step();
            }
            return;
        };
        if let Some(frame_log) = frame_log {
            if let Some((number, drawn)) = step.drawn {
                frame_log.warm_up_drawn(
                    number,
                    drawn.map_err(|not_presented| not_presented.reason()),
                    None,
                );
            }
            if step.ended {
                frame_log.happening("warm-up ended", "");
            }
        }
    }
}
