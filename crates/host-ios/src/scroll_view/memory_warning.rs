use drawing::KeptImagesToLetGo;
use host_apple::ScrollerHost;
use host_contract::HostTime;
use objc2::{DefinedClass, sel};
use objc2_foundation::NSNotificationCenter;
use objc2_ui_kit::UIApplicationDidReceiveMemoryWarningNotification;

use super::{HostScrollView, Running};

impl Running {
    pub(super) fn let_go_of_every_kept_image(&mut self) {
        self.drawing
            .let_go_of_kept_images(KeptImagesToLetGo::All, self.timing.frame_log.as_ref());
    }
}

impl HostScrollView {
    pub(super) fn follow_memory_warnings(&self) {
        // SAFETY: the name is a constant string that UIKit defines and never frees.
        let name = unsafe { UIApplicationDidReceiveMemoryWarningNotification };
        // SAFETY: the notification centre holds its observer weakly and stops calling it once it is freed, and the
        // scroll view defines `memoryWarned:`, taking the notification as its one argument.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(memoryWarned:),
                Some(name),
                None,
            );
        }
    }

    pub(super) fn warn_of_low_memory(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        let now = HostTime(running.timing.started.elapsed());
        let running = &mut *running;
        running.drawing.take_memory_warning(
            running.host.as_mut(),
            running.timing.frame_log.as_ref(),
            now,
        );
        if (running.host.as_ref()).is_some_and(ScrollerHost::wants_layout) {
            self.need_layout();
        }
    }
}
