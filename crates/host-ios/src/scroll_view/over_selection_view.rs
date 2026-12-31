use super::HostScrollView;

impl HostScrollView {
    /// Keeps the view the app's frame over the selection is drawn into where the screen shows it, as this scroll view
    /// moves. It lies in this scroll view's content, over the text input view and the child scroll views and under the
    /// bar, so that nothing the frame draws there, such as the info sidebar, covers the bar.
    pub fn keep_over_selection_view_on_screen(&self) {
        let view = self.area_views().over_selection();
        let on_screen = self.bounds();
        if view.frame() != on_screen {
            view.setFrame(on_screen);
        }
    }
}
