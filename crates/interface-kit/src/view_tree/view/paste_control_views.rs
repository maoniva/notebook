use std::rc::Rc;

use host_contract::PlatformPasteControl;

use crate::view_tree::property::Property;
use crate::view_tree::style::Style;
use crate::view_tree::view::View;

/// Where a view says the platform's paste control goes, read when the frame is drawn.
#[derive(Clone)]
pub struct PasteControlPlace(Rc<dyn Fn() -> Option<PlatformPasteControl>>);

impl PasteControlPlace {
    /// Where the paste control goes now, if anywhere.
    pub fn now(&self) -> Option<PlatformPasteControl> {
        (self.0)()
    }
}

/// A view of no size that puts the platform's paste control where a property says, into the frame's `paste_control`,
/// or nowhere for `None`. The first such view in tree order whose property gives one places it, after any wrapped
/// control that gives one. It stands for the paste control's slot until the frame holds platform views as slots.
#[must_use]
pub fn paste_control_place<A>(place: impl Property<Option<PlatformPasteControl>>) -> View<A> {
    let mut view = View::new("paste control place", Style::COLUMN, Vec::new());
    view.paste_control = Some(PasteControlPlace(Rc::new(move || {
        place.read_with(|place| *place)
    })));
    view
}
