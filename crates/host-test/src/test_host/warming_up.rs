use drawing::DisplayList;
use host_contract::App;
use host_shared::{AppActivity, FirstUse, WarmUp};

use crate::TestHost;

impl<A: App> TestHost<A> {
    /// Runs a warm-up as a real host does once its first frame is presented and the app is idle
    /// (`host_shared::WarmUp`), drawing a frame first if none was drawn yet, and gives the display lists the app warms
    /// up with, in order. The test host has no renderer to warm up, so they are only given back.
    /// While a menu, an alert or a day picker of the platform's is open it takes no step.
    pub fn warm_up(&mut self) -> Vec<DisplayList> {
        self.warm_up_seeing_the_app_after_each_view(|_| {})
    }

    /// Runs a warm-up as [`Self::warm_up`] does, calling `see` with the app after each view it warms up with, when an
    /// event could reach it before the next.
    pub fn warm_up_seeing_the_app_after_each_view(
        &mut self,
        mut see: impl FnMut(&A),
    ) -> Vec<DisplayList> {
        if self.last_frame.is_none() {
            self.draw_frame();
        }
        let mut warm_up = WarmUp::new(&FirstUse {
            warm_up: true,
            keep_pipelines: false,
        });
        warm_up.frame_presented();
        let mut display_lists = Vec::new();
        let steps = warm_up.steps_now(AppActivity {
            frame_or_layout_wanted: false,
            wake_due: false,
            platform_menu_or_alert_open: self.platform_menu().is_some()
                || self.platform_alert().is_some()
                || self.platform_day_picker().is_some(),
        });
        if !steps {
            return Vec::new();
        }
        while let Some((_, display_list)) = warm_up.next_display_list(&mut self.app) {
            display_lists.push(display_list);
            see(&self.app);
        }
        self.take_app_requests();
        display_lists
    }
}
