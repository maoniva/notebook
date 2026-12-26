use drawing::KeptImagesToLetGo;
use host_contract::{App, HostTime};
use host_shared::FrameLog;

use crate::{LayerDrawing, ScrollerHost};

/// Takes the platform's warning that memory is short.
///
/// Writes `memory warning` to `frame_log`, has `drawing` let go of the kept images the last frame did not show, and
/// tells the app of `host`. Each of the three may be missing, and the others are still used.
pub fn take_memory_warning<A: App>(
    host: Option<&mut ScrollerHost<A>>,
    drawing: Option<&mut LayerDrawing>,
    frame_log: Option<&FrameLog>,
    now: HostTime,
) {
    if let Some(frame_log) = frame_log {
        frame_log.happening("memory warning", "");
    }
    if let Some(drawing) = drawing {
        drawing.let_go_of_kept_images(KeptImagesToLetGo::NotShownInTheLastFrame, frame_log);
    }
    if let Some(host) = host {
        host.warn_of_low_memory(now);
    }
}
