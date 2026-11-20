use host_contract::{App, EventOutcome, ScrollerMotion};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    /// Drops a move of a scroller the host owns, with a line in the frame log: the Linux host owns none, and gives
    /// `Ignored`.
    pub fn move_scroller(&mut self, scroller_offset: f64, motion: ScrollerMotion) -> EventOutcome {
        self.parts.frame_log.write_line(&format!(
            "input dropped, since the Linux host owns no scroller: a move to {scroller_offset} {motion:?}"
        ));
        EventOutcome::Ignored
    }

    /// Where the scroller the host owns is: the Linux host owns none.
    pub const fn scroller(&self) -> Option<(f64, f64)> {
        None
    }
}
