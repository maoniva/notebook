use host_contract::{Scroller, ScrollerMove};
use objc2::DefinedClass;
use objc2_core_foundation::{CGPoint, CGSize};

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use host_apple::ScrollerChange;
use host_shared::FrameLog;
use objc2_ui_kit::UIScrollView;

impl HostScrollView {
    pub(super) fn apply(&self, change: ScrollerChange, frame_log: Option<&FrameLog>) -> bool {
        let own = self.ivars().scroller.get();
        match change {
            ScrollerChange::Set {
                scroller,
                offset_moved,
            } if own.is_none_or(|name| name == scroller.name) => {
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

    fn apply_set(&self, scroller: Scroller, offset_moved: bool, frame_log: Option<&FrameLog>) {
        let width = self.bounds().size.width;
        let decelerating_before = self.isDecelerating();
        set_content_size_where_scrolled(self, CGSize::new(width, scroller.extent));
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

/// Sets the size of `scroll_view`'s content and leaves it scrolled where it was. `UIKit` itself puts a scroll view that
/// is past an end back at that end at once when its content's size changes, which cuts a bounce short.
pub(super) fn set_content_size_where_scrolled(scroll_view: &UIScrollView, size: CGSize) {
    let offset = scroll_view.contentOffset();
    scroll_view.setContentSize(size);
    if scroll_view.contentOffset() != offset {
        scroll_view.setContentOffset(offset);
    }
}
