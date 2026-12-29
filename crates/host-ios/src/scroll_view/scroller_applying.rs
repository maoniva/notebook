use geometry::Rect;
use host_contract::{App, Scroller, ScrollerMove};
use objc2::DefinedClass;
use objc2_core_foundation::{CGPoint, CGSize};

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use host_apple::{ScrollerChange, ScrollerHost};
use host_shared::FrameLog;
use objc2_ui_kit::{UIEdgeInsets, UIScrollView};

impl HostScrollView {
    /// How far a point of the text input view lies down from the same point of the app area: the view lies in this
    /// scroll view's content, so it is this scroll view's offset, as the app has it, also for text that does not
    /// scroll with it, such as a field of the kit's.
    pub fn text_input_view_offset(&self, host: &ScrollerHost<Box<dyn App>>) -> f64 {
        self.ivars()
            .scroller
            .get()
            .map_or(0.0, |name| host.app_scroller_offset(name))
    }

    /// Whether this scroll view scrolls the text the app takes input for, as it does not a field of the kit's.
    pub fn scrolls_the_text_input(&self, host: &ScrollerHost<Box<dyn App>>) -> bool {
        self.ivars().scroller.get() == host.text_input_scroller()
    }

    pub(super) fn apply(&self, change: ScrollerChange, frame_log: Option<&FrameLog>) -> bool {
        let own = self.ivars().scroller.get();
        let becomes_own = |scroller: Scroller| {
            own.map_or_else(
                || !scroller.lies_in_sheet_area(),
                |name| name == scroller.name,
            )
        };
        match change {
            ScrollerChange::Set {
                scroller,
                offset_moved,
            } if becomes_own(scroller) => {
                self.ivars().scroller.set(Some(scroller.name));
                self.apply_set(scroller, offset_moved, frame_log);
                true
            }
            ScrollerChange::Removed(name) if own == Some(name) => {
                self.ivars().scroller.set(None);
                false
            }
            ScrollerChange::Set {
                scroller,
                offset_moved,
            } => {
                self.ivars()
                    .children
                    .borrow_mut()
                    .apply_scroller(self, scroller, offset_moved);
                false
            }
            ScrollerChange::Removed(name) => {
                self.ivars().children.borrow_mut().remove(name);
                false
            }
        }
    }

    fn put_notebook_bar_at_right_edge_of(&self, region: Rect) {
        let edge = f64::from(region.origin.x + region.size.width);
        let insets = UIEdgeInsets {
            top: 0.0,
            left: 0.0,
            bottom: 0.0,
            right: self.bounds().size.width - edge,
        };
        if insets != self.verticalScrollIndicatorInsets() {
            self.setVerticalScrollIndicatorInsets(insets);
        }
    }

    fn apply_set(&self, scroller: Scroller, offset_moved: bool, frame_log: Option<&FrameLog>) {
        let width = self.bounds().size.width;
        let decelerating_before = self.isDecelerating();
        set_content_size_keeping_offset(self, CGSize::new(width, scroller.extent));
        self.put_notebook_bar_at_right_edge_of(scroller.region);
        let offset = CGPoint::new(0.0, scroller.scroller_offset);
        match (offset_moved, scroller.moved) {
            (false, _) => {}
            (true, ScrollerMove::KeepMotion) => self.setContentOffset(offset),
            (true, ScrollerMove::Animate | ScrollerMove::Jump) => {
                self.setContentOffset_animated(offset, false);
            }
        }
        if let Some(frame_log) = frame_log {
            frame_log.happening(
                "scroller set",
                &format!(
                    "name={:?} moved={:?} extent={:.1} offset={:.1} offset_moved={offset_moved} \
                     decelerating_before={} decelerating_after={}",
                    scroller.name.0,
                    scroller.moved,
                    scroller.extent,
                    scroller.scroller_offset,
                    decelerating_before,
                    self.isDecelerating()
                ),
            );
        }
    }
}

pub(super) fn set_content_size_keeping_offset(scroll_view: &UIScrollView, size: CGSize) {
    let offset = scroll_view.contentOffset();
    scroll_view.setContentSize(size);
    if scroll_view.contentOffset() != offset {
        scroll_view.setContentOffset(offset);
    }
}
