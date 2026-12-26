use host_contract::{Scroller, ScrollerMove};
use objc2::DefinedClass;
use objc2_core_foundation::{CGPoint, CGSize};

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use host_apple::ScrollerChange;
use host_shared::FrameLog;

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
        let offset_before = self.contentOffset().y;
        self.setContentSize(CGSize::new(width, scroller.extent));
        let offset_after_extent = self.contentOffset().y;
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
                     offset_before={offset_before:.1} offset_after_extent={offset_after_extent:.1} \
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
