use host_apple::ScrollerHost;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostContentView, Running};
use crate::application::stop_application;

impl HostContentView {
    /// Tells the app the person asked to close the window, and closes it if the app agrees.
    pub fn request_close(&self) {
        self.with_host(ScrollerHost::request_close);
    }

    /// Whether the app agreed to close the window and the program is ending.
    pub fn has_ended(&self) -> bool {
        self.ivars().ended.get()
    }

    pub(super) fn end_program(&self) {
        if self.ivars().ended.replace(true) {
            return;
        }
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            let Running { views, timing, .. } = &mut *running;
            views.report_frames_left(timing.frame_log.as_ref());
        } else {
            eprintln!("notebook: the frames left to finish went uncounted: the window was busy");
        }
        if let Some(window) = self.window() {
            window.close();
        }
        stop_application(self.mtm());
    }
}
