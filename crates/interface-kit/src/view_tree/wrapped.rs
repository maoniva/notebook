use std::any::Any;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest, HostTime, TextInputDocument};

use crate::describing::ControlDescriptions;
use crate::view_tree::views_seen::{FocusRequest, ViewsSeen};

/// One of today's controls, held by a view of the tree while the interface moves onto it.
///
/// It is offered every pointer and scroll event before the views, wherever the point lies, so it ignores a point
/// outside its own size. Its descriptions and its scrollers' regions are moved into the app area by the kit; its text
/// input document's places are not, so its view must sit at the app area's origin while it has the keyboard's focus.
///
/// It draws again in every frame, from plain fields that no graph tracks, so the check for missed reads passes over
/// it. No screen of the notebook is one; the kit's tests keep it until the deletion of the old controls (#342)
/// (`docs/design/components.md`, "Running an app's screens as wrapped controls").
pub trait WrappedControl: Any {
    /// Takes one host event, before the views under it, and says how the event ended if it settled it, used or not, as
    /// a dialog settles every input while it shows; `None` offers it on, to the controls and views under it.
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome>;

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

    /// Takes what the views beside it describe and where the kit's keyboard focus is, after each event and before each
    /// frame.
    fn follow_views(&mut self, views: &ViewsSeen) {
        let _ = views;
    }

    /// Where it asks the kit to move the keyboard's focus. The kit takes it each time it tells the wrapped controls of the
    /// views, after each event and before each frame, once before telling them and once after, and once more after an
    /// event's actions are applied. The kit moves the focus, follows the text input to it and tells the controls the new
    /// focus. `None` asks nothing. Requests from several wrapped controls are applied in tree order, so the last usable one
    /// wins. A `MoveTo` whose control no view describes yet is kept and applied once a view describes it, within the same
    /// event when an action of that event shows it; when it starts to wait the kit asks for a frame, and it ends when a
    /// newer request replaces it or when the first frame drawn after the one it was taken in still shows no such view, or,
    /// for a request made while actions are applied in an event that does not lay the tree out again, the frame after the
    /// one that first tries it.
    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        None
    }
}
