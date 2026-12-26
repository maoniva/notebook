use host_apple::take_memory_warning;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::HostContentView;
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
        self.with_running(|running, now| {
            take_memory_warning(
                running.host.as_mut(),
                Some(&mut running.views.drawing),
                running.timing.frame_log.as_ref(),
                now,
            );
        });
    }
}
