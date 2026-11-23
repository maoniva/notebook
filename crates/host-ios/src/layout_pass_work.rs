use crate::one_present_per_commit::{OnePresentPerCommit, PresentChoice};

/// What a layout pass of the iOS host does, chosen before it builds a frame.
///
/// A pass that wants a frame after one was presented in its commit holds it for the next refresh
/// ([`OnePresentPerCommit`]). Such a pass builds no frame and applies none of the scroller or text input changes the
/// app asked for: applying them moves UIKit's views, which makes UIKit lay out again within the same commit, so the
/// commit could not end and the held frame would never be presented. The changes wait for the pass at the next
/// refresh, which builds its frame first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutPassWork {
    /// Build the app's frame if it wants one, present it, and apply the scroller and text input changes.
    DrawAndApply,
    /// Build no frame and apply nothing: a layout pass at the next refresh does both.
    WaitForNextRefresh,
}

impl LayoutPassWork {
    /// Chooses the work of a layout pass in the commit `presents` follows, which wants a frame or not.
    pub const fn choose(presents: &mut OnePresentPerCommit, frame_wanted: bool) -> Self {
        if !frame_wanted {
            return Self::DrawAndApply;
        }
        match presents.choose() {
            PresentChoice::PresentNow => Self::DrawAndApply,
            PresentChoice::HoldForNextRefresh => Self::WaitForNextRefresh,
        }
    }
}
