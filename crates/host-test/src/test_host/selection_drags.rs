use host_contract::{App, EventOutcome, HostEventKind};

use super::TestHost;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformSelectionDrag {
    UnderWay,
    Ended,
}

impl<A: App> TestHost<A> {
    /// Tells the app a finger began dragging the selection by a gesture of the platform's (`true`), or ended it.
    pub fn send_platform_selection_drag(&mut self, started: bool) -> EventOutcome {
        self.selection_drag = if started {
            PlatformSelectionDrag::UnderWay
        } else {
            PlatformSelectionDrag::Ended
        };
        self.deliver(if started {
            HostEventKind::PlatformSelectionDragStarted
        } else {
            HostEventKind::PlatformSelectionDragEnded
        })
    }
}
