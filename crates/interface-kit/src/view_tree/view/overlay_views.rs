use std::cell::Cell;
use std::rc::Rc;

use geometry::Point;
use reactive_values::derived_for_kit;

use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{View, component};
use reactive_values::Derived;

/// What a view sends for a secondary press on it, given the point in the app area.
pub type OnSecondaryPress<A> = Rc<dyn Fn(Point) -> Sent<A>>;

/// What a view that shows a component while a value is true keeps, to set the component up again later.
pub struct ShownWhen<A> {
    pub shown: Derived<bool>,
    pub set_up: Box<dyn Fn() -> View<A>>,
    pub awaits_hover: Option<Cell<bool>>,
}

impl<A> View<A> {
    /// The view, of [`crate::shown_when`], hovering what it shows as soon as it shows it, when it shows it under a
    /// pointer that stays still, such as a button that fades in where the mouse waits for it.
    #[must_use]
    pub const fn hovered_as_it_shows(mut self) -> Self {
        if let Some(shown_when) = &mut self.shown_when {
            shown_when.awaits_hover = Some(Cell::new(false));
        }
        self
    }

    /// The view opening the component `set_up`, as [`component`] sets it up, while a property's value is true: an
    /// overlay, such as a menu, a dialog or a calendar.
    ///
    /// The component is set up in a scope inside the one this view was built in, the opener's, so it reads the
    /// opener's handles, and it goes with the opener's scope. The kit lays it out over the whole app area, on top of
    /// everything, as a [`crate::LayerKind::Overlay`] layer, and offers it every event first. When the value turns false each
    /// of its leaves is told to [`crate::Leaf::close`], and it is dropped once it is still; when the opener goes it is dropped
    /// at once. A view may open several overlays, such as a menu and the dialog one of its items asks for; of those
    /// open, the last in the order they are declared lies on top and is offered events.
    #[must_use]
    pub fn overlay<P: Copy + 'static>(
        mut self,
        shown: impl Property<bool>,
        name: &'static str,
        props: P,
        set_up: fn(P) -> Self,
    ) -> Self
    where
        A: 'static,
    {
        self.overlays.push(ShownWhen {
            shown: derived_for_kit("overlay shown", move || shown.read_with(|shown| *shown)),
            set_up: Box::new(move || component(name, props, set_up)),
            awaits_hover: None,
        });
        self
    }

    /// The view sending the action a plain function gives of the point, in the app area, of a secondary press on it, as
    /// a context menu asks, unless a view over it takes the secondary press first.
    #[must_use]
    pub fn on_secondary_press(mut self, on_press: fn(Point) -> A) -> Self
    where
        A: 'static,
    {
        self.on_secondary_press = Some(Rc::new(move |point| Sent::Action(on_press(point))));
        self
    }
}
