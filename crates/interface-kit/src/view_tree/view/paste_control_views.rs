use drawing::DisplayList;
use geometry::Size;
use host_contract::PlatformPasteControl;

use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::property::Property;
use crate::view_tree::view::{View, leaf};

struct PasteControlPlace<P> {
    place: P,
}

impl<A, P: Property<Option<PlatformPasteControl>>> Leaf<A> for PasteControlPlace<P> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn paste_control(&self) -> Option<PlatformPasteControl> {
        self.place.read_with(|place| *place)
    }
}

/// A view of no size that puts the platform's paste control into the frame's `paste_control` where a property says.
///
/// It puts it nowhere for `None`. The first such view in tree order whose property gives one places it, after any
/// wrapped control that gives one. It stands for the paste control's slot until the frame holds platform views as
/// slots.
#[must_use]
pub fn paste_control_place<A>(place: impl Property<Option<PlatformPasteControl>>) -> View<A> {
    let mut view = leaf("paste control place", PasteControlPlace { place });
    view.named_by_builder = true;
    view
}
