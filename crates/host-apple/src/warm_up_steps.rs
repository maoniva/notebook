use drawing::DisplayList;
use host_contract::App;
use host_shared::WarmUp;

use crate::ScrollerHost;

impl<A: App> ScrollerHost<A> {
    /// The app's next display list to warm the renderer up with, with its number, or `None` before the first frame
    /// is presented and once the app has none left, which ends `warm_up`.
    pub fn warm_up_display_list(&mut self, warm_up: &mut WarmUp) -> Option<(usize, DisplayList)> {
        warm_up.next_display_list(&mut self.app)
    }
}
