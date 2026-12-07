use drawing::DisplayList;
use geometry::Size;
use host_contract::PlatformPasteControl;

use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::property::Property;
use crate::view_tree::view::{View, leaf};

struct PasteControlSlot<P> {
    place: P,
}

impl<A, P: Property<Option<PlatformPasteControl>>> Leaf<A> for PasteControlSlot<P> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn paste_control(&self) -> Option<PlatformPasteControl> {
        self.place.read_with(|place| *place)
    }
}

/// A view of no size that emits the slot of the platform's paste control where a property says.
///
/// The place is in the app area. It emits the slot on a host whose paste control is the platform's, and nothing on
/// any other host or for `None`.
///
/// The slot goes at the end of the root's list, above everything, since the control lies over the toolbar and a slot
/// may sit in no group that fades or scales as the toolbar does: it carries its own opacity and scaling. The first
/// such view in tree order whose property gives a place emits the slot.
#[must_use]
pub fn paste_control_slot<A>(place: impl Property<Option<PlatformPasteControl>>) -> View<A> {
    let mut view = leaf("paste control slot", PasteControlSlot { place });
    view.named_by_builder = true;
    view
}
