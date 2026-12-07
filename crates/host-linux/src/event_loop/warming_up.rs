use host_contract::App;
use host_shared::{FrameLog, WarmUp};

use super::OpenWindow;

pub(super) fn warm_up_step<A: App>(
    open: &mut OpenWindow<A>,
    warm_up: &mut WarmUp,
    frame_log: Option<&FrameLog>,
) {
    if !warm_up.has_step_waiting() {
        return;
    }
    match open.host.warm_up_display_list(warm_up) {
        Some((number, display_list)) => {
            let scale = open.host.state().area.scale;
            let drawn = open.drawing.warm_up(&display_list, scale);
            open.drawing.log_compiled_programs(frame_log);
            let pipelines_not_kept = open.drawing.take_pipelines_not_kept();
            if let Some(frame_log) = frame_log {
                frame_log.warm_up_drawn(number, drawn, Some(open.drawing.kept_pipelines_read()));
                for why in pipelines_not_kept {
                    frame_log.happening("pipeline not kept", &why);
                }
            }
        }
        None => {
            if let Some(frame_log) = frame_log {
                frame_log.happening("warm-up ended", "");
            }
        }
    }
}
