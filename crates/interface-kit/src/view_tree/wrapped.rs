use std::any::Any;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest, HostTime, TextInputDocument};

use crate::describing::ControlDescriptions;

/// One of today's controls, held by a view of the tree while the interface moves onto it.
///
/// It is offered every pointer and scroll event before the views, wherever the point lies, so it ignores a point
/// outside its own size. Its descriptions and its scrollers' regions are moved into the app area by the kit; its text
/// input document's places are not, so its view must sit at the app area's origin while it has the keyboard's focus.
///
/// It draws again in every frame, from plain fields that no graph tracks, so the check for missed reads passes over
/// it. It goes, with the controls, once every screen is a view (`docs/design/components.md`, "The kit's views").
pub trait WrappedControl: Any {
    /// Takes one host event, before the views under it, and says whether it used it.
    fn handle_event(&mut self, event: &HostEvent) -> EventOutcome;

    /// Moves its animations on to `time`, before a frame is drawn.
    fn advance(&mut self, time: HostTime) {
        let _ = time;
    }

    /// Draws it, in the coordinates of its view.
    fn draw(&mut self, display_list: &mut DisplayList);

    /// What lies under `point`, in the coordinates of its view.
    fn hit_kind(&self, point: Point) -> HitKind;

    /// The text input document of whatever in it has the keyboard's focus.
    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    /// Moves the requests it queued onto the end of `requests`, oldest first.
    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>);

    /// Adds what it shows to `descriptions`.
    fn describe(&self, descriptions: &mut ControlDescriptions) {
        let _ = descriptions;
    }
}
