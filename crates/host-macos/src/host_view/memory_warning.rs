use drawing::KeptImagesToLetGo;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::{HostContentView, Running};
use crate::memory_pressure::MemoryPressureWarnings;

impl HostContentView {
    pub(super) fn follow_memory_pressure(&self) {
        let content_view = Weak::new(self);
        let warnings = MemoryPressureWarnings::listen(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.warn_of_low_memory();
            }
        });
        let _ = self.ivars().memory_pressure.set(warnings);
    }

    fn warn_of_low_memory(&self) {
        self.note_happening("memory warning", "");
        self.with_running(|running, now| {
            let Running {
                host,
                views,
                timing,
                ..
            } = running;
            views.drawing.let_go_of_kept_images(
                KeptImagesToLetGo::NotShownInTheLastFrame,
                timing.frame_log.as_ref(),
            );
            if let Some(host) = host.as_mut() {
                host.warn_of_low_memory(now);
            }
        });
    }
}
