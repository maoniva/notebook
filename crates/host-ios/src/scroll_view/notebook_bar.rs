use geometry::Rect;
use objc2::DefinedClass;
use objc2_ui_kit::{UIEdgeInsets, UIView};

use super::HostScrollView;

/// What puts the notebook's scroll bar, which `UIKit` draws, over the app's frame and at the right edge of the region
/// the app gave the notebook's scroller.
impl HostScrollView {
    /// Keeps the view the app's frame over the selection is drawn into where the screen shows it, as this scroll view
    /// moves. It lies in this scroll view's content, over the text input view and the child scroll views and under the
    /// bar, so that nothing the frame draws there, such as the info sidebar, covers the bar.
    pub(super) fn keep_over_selection_view_on_screen(&self) {
        let view = &self.ivars().over_selection_view;
        let on_screen = self.bounds();
        if view.frame() != on_screen {
            view.setFrame(on_screen);
        }
    }

    /// Adds the scroll view of a child scroller to the content, under what the app's frame draws over the selection.
    pub(super) fn add_child_scroll_view(&self, child: &UIView) {
        self.insertSubview_belowSubview(child, &self.ivars().over_selection_view);
    }

    pub(super) fn put_bar_at_right_edge_of(&self, region: Rect) {
        let edge = f64::from(region.origin.x + region.size.width);
        let insets = UIEdgeInsets {
            right: self.bounds().size.width - edge,
            ..self.verticalScrollIndicatorInsets()
        };
        if insets != self.verticalScrollIndicatorInsets() {
            self.setVerticalScrollIndicatorInsets(insets);
        }
    }
}
