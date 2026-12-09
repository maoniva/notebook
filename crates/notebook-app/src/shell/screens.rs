use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest};
use interface_kit::WrappedControl;

/// The last of today's screens, wrapped as one control of the view tree until #528: it draws nothing, describes
/// nothing, takes no event and offers none to the toolbar row's scroll view. Where the notebook view's input goes
/// instead is in `docs/design/components.md`, "The kit's views".
#[derive(Debug)]
pub struct WrappedScreen;

impl WrappedScreen {
    /// The name of the view that wraps it, which a script and a failing check name it by.
    pub const NAME: &str = "notebook view screen";
}

impl WrappedControl for WrappedScreen {
    fn handle_event(&mut self, _: &HostEvent) -> Option<EventOutcome> {
        None
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}
