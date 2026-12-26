use drawing::KeptImagesToLetGo;
use host_contract::HostTime;
use objc2::{DefinedClass, sel};
use objc2_foundation::NSNotificationCenter;
use objc2_ui_kit::UIApplicationDidReceiveMemoryWarningNotification;

use super::{HostScrollView, Running};

impl Running {
    /// Has the renderer let go of every kept image, as when the app leaves the screen, where the system ends first the
    /// apps that hold the most memory.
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

    /// Tells the app the system warned that memory is short, and has the renderer let go of the kept images the last
    /// frame did not show.
    pub(super) fn warn_of_low_memory(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        let now = HostTime(running.timing.started.elapsed());
        let Running {
            host,
            timing,
            drawing,
            ..
        } = &mut *running;
        let frame_log = timing.frame_log.as_ref();
        if let Some(frame_log) = frame_log {
            frame_log.happening("memory warning", "");
        }
        drawing.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame, frame_log);
        if let Some(host) = host.as_mut() {
            host.warn_of_low_memory(now);
            if host.wants_layout() {
                self.need_layout();
            }
        }
    }
}
