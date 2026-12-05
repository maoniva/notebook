use host_contract::App;
use host_linux::parts::WindowDrawingPreparation;
use host_shared::{FirstUse, FirstUseArrangement, WarmUp};

use super::DrivenParts;

pub(super) fn prepared(checks_the_warm_up: bool) -> (WindowDrawingPreparation, WarmUp) {
    if !checks_the_warm_up {
        return (
            WindowDrawingPreparation::start(FirstUse::default(), None),
            WarmUp::new(&FirstUse::default()),
        );
    }
    let first_use = FirstUse::arranged(FirstUseArrangement::WarmUp);
    (
        WindowDrawingPreparation::start(first_use, None).naming_compiled_programs(),
        WarmUp::new(&first_use),
    )
}

impl<A: App> DrivenParts<A> {
    pub(super) fn warm_up_once_presented(&mut self) {
        self.drawing.log_compiled_programs(Some(&self.frame_log));
        self.warm_up.frame_presented();
        if !self.warm_up.has_step_waiting() {
            return;
        }
        while let Some((number, display_list)) = self.host.warm_up_display_list(&mut self.warm_up) {
            let drawn = self
                .drawing
                .warm_up(&display_list, self.host.state().area.scale);
            self.drawing.log_compiled_programs(Some(&self.frame_log));
            self.frame_log
                .warm_up_drawn(number, drawn, Some(self.drawing.kept_pipelines_read()));
        }
        self.frame_log.happening("warm-up ended", "");
    }
}
