use objc2::rc::Weak;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, sel};

use super::HostScrollView;
use crate::ios::commit_ends::CommitEnds;
use crate::ios::one_present_per_commit::AfterCommit;

impl HostScrollView {
    pub(super) fn present_frames_held_at_commit_ends(&self, mtm: MainThreadMarker) {
        let scroll_view = Weak::new(self);
        let commit_ends = CommitEnds::observe(mtm, move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.end_commit();
            }
        });
        let _ = self.ivars().commit_ends.set(commit_ends);
    }

    fn end_commit(&self) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            return;
        };
        if running.drawing.end_commit() == AfterCommit::LayOutAtNextRefresh {
            drop(running);
            let target: &AnyObject = self.as_ref();
            // SAFETY: the scroll view defines `presentHeldFrame:` taking the display link as its one argument.
            unsafe { (self.ivars().held_frame_refresh).start(target, sel!(presentHeldFrame:)) };
        }
    }
}
