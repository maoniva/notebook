use host_apple::ScrollerHost;
use host_contract::App;
use objc2::DefinedClass;

use super::HostScrollView;

impl HostScrollView {
    /// Lays the platform's views that go with the frame just presented: its paste control over the toolbar's, and
    /// the mask that shows its selection views beneath what the frame names as lying over them.
    pub fn lay_platform_views_over_frame(&self, host: &ScrollerHost<Box<dyn App>>) {
        if let Some(paste_control) = self.ivars().paste_control.get() {
            paste_control.place(host.paste_control());
        }
        if let (Some(selection_cover), Some(app_area)) =
            (self.ivars().selection_cover.get(), self.superview())
        {
            let scale = geometry::pixels_from_f64(self.contentScaleFactor());
            selection_cover.place(host.selection_cover(), &app_area, scale);
        }
    }
}
