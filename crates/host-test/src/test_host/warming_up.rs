use drawing::DisplayList;
use host_contract::App;
use host_shared::{FirstUse, WarmUp};

use crate::TestHost;

impl<A: App> TestHost<A> {
    /// Runs a warm-up as a real host does once its first frame is presented and the app is idle
    /// (`host_shared::WarmUp`), drawing a frame first if none was drawn yet, and gives the display lists the app warms
    /// up with, in order. The test host has no renderer to warm up, so they are only given back.
    pub fn warm_up(&mut self) -> Vec<DisplayList> {
        if self.last_frame.is_none() {
            self.draw_frame();
        }
        let mut warm_up = WarmUp::new(&FirstUse {
            warm_up: true,
            keep_pipelines: false,
        });
        warm_up.frame_presented();
        let mut display_lists = Vec::new();
        while let Some((_, display_list)) = warm_up.next_display_list(&mut self.app) {
            display_lists.push(display_list);
        }
        self.take_app_requests();
        display_lists
    }
}
