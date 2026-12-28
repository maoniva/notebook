use drawing::{Colour, DisplayList};
use geometry::{Scaling, Size};
use host_contract::PlatformPasteControl;
use reactive_values::derived_for_kit;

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
/// The place is in the area the view lies in, one of a platform sheet in the sheet area from
/// [`SheetArea::CORNER`](host_contract::SheetArea::CORNER). It emits the slot on a host whose paste control is the
/// platform's, and nothing on any other host or for `None`.
///
/// The slot goes at the end of the root's list, or of the sheet's for a view in a platform sheet, above everything,
/// since the control lies over the toolbar and a slot may sit in no group that fades or scales as the toolbar does:
/// it carries its own opacity and scaling. The first such view of each area in tree order whose property gives a
/// place emits that area's slot, but one in an overlay over the app area emits none.
#[must_use]
pub fn paste_control_slot<A>(place: impl Property<Option<PlatformPasteControl>>) -> View<A> {
    let mut view = leaf("paste control slot", PasteControlSlot { place });
    view.named_by_builder = true;
    view
}

/// How the platform's paste control looks over a view of the app's, whose place the kit gives it.
///
/// Each field is the [`PlatformPasteControl`]'s of its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PasteControlLook {
    /// The colour of its word.
    pub ink: Colour,
    /// The colour behind its word, opaque.
    pub fill: Colour,
    /// How much of it shows, from 0 to 255.
    pub opacity: u8,
    /// How it is drawn smaller or larger, about a point of the area the view lies in.
    pub scaling: Scaling,
    /// It takes a press, while the view it lies over is within the person's reach.
    pub takes_presses: bool,
}

impl<A> View<A> {
    /// The view with the platform's paste control over it, in the look a property gives, such as a bar's button.
    ///
    /// The view's place, as any scroll leaves it in the same frame, is clipped to the nearest view around it that
    /// clips what is inside it, such as the bar's capsule. There is no control while none of the view lies inside
    /// that one, or while the look is `None`. Its slot goes where [`paste_control_slot`]'s does, on the same hosts;
    /// the first of either in tree order in each area that gives a place emits the slot.
    #[must_use]
    pub fn platform_paste_control_over(
        mut self,
        look: impl Property<Option<PasteControlLook>>,
    ) -> Self {
        self.keep_animated(&look);
        self.paste_control_look = Some(derived_for_kit("paste control look", move || {
            look.read_with(|look| *look)
        }));
        self
    }
}
