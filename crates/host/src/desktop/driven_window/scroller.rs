use host_contract::{App, EventOutcome, Scroller, ScrollerMotion, ScrollerName};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    /// Drops a move of a scroller the host owns, with a line in the frame log: the Linux host owns none, and gives
    /// `Ignored`.
    pub fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        self.parts.frame_log.write_line(&format!(
            "input dropped, since the Linux host owns no scrollers: a move of {:?} to {scroller_offset} {motion:?}",
            name.0
        ));
        EventOutcome::Ignored
    }

    /// The scrollers the host owns: the Linux host owns none.
    pub const fn scrollers(&self) -> Vec<Scroller> {
        Vec::new()
    }
}
