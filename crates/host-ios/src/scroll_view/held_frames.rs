use objc2::rc::Weak;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, sel};

use super::HostScrollView;
use crate::commit_ends::CommitEnds;
use crate::one_present_per_commit::AfterCommit;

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

    pub(super) fn lay_out_typing_turns_before_commit(&self, mtm: MainThreadMarker) {
        let scroll_view = Weak::new(self);
        let before_commits = CommitEnds::observe_before_commit(mtm, move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.lay_out_typing_turn();
            }
        });
        let _ = self.ivars().before_commits.set(before_commits);
    }

    /// Notes that the person typed in this turn of the run loop.
    pub fn note_typing(&self) {
        let mut turn = self.ivars().typing_turn.get();
        turn.note_typing();
        self.ivars().typing_turn.set(turn);
    }

    fn lay_out_typing_turn(&self) {
        let mut turn = self.ivars().typing_turn.get();
        let lays_out = turn.lays_out_before_commit();
        self.ivars().typing_turn.set(turn);
        if lays_out && let Some(root) = self.root() {
            root.layoutIfNeeded();
        }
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
