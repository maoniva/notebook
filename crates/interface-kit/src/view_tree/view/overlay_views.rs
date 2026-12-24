use std::rc::Rc;

use geometry::Point;
use reactive_values::derived_for_kit;

use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{View, component_set_up_later};
use reactive_values::Derived;

/// What a view sends for a secondary press on it, given the point in the app area.
pub type OnSecondaryPress<A> = Rc<dyn Fn(Point) -> Sent<A>>;

/// What a view that shows a component while a value is true keeps, to set the component up again later.
pub struct ShownWhen<A> {
    pub shown: Derived<bool>,
    pub set_up: Box<dyn Fn() -> View<A>>,
}

/// An overlay a view opens: the component it shows while a value is true, and what the kit sends to close it, which only
/// one opened by [`View::overlay_of_views`] names.
pub struct OverlayOpening<A> {
    pub shown_when: ShownWhen<A>,
    pub close: Option<Sent<A>>,
}

/// A component of several views opened as an overlay, and the action that closes it.
#[derive(Debug)]
pub struct OverlayOfViews<P, A> {
    /// Sets up the component, as [`component`] does.
    pub set_up: fn(P) -> View<A>,
    /// The action the kit sends to close the overlay, which turns the value that shows it false.
    pub close: A,
}

impl<A> View<A> {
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
        self.overlays.push(OverlayOpening {
            shown_when: overlay_shown_when(shown, name, props, set_up),
            close: None,
        });
        self
    }

    /// The view opening the component `overlay` sets up as [`Self::overlay`] does, an overlay of several views whose
    /// own view spans the app area, such as a panel over the page.
    ///
    /// While it is the topmost open overlay, Escape that no view of it takes, and a primary press at a point where none
    /// of its views lies, send its closing action, and the press reaches nothing under it.
    #[must_use]
    pub fn overlay_of_views<P: Copy + 'static>(
        mut self,
        shown: impl Property<bool>,
        name: &'static str,
        props: P,
        overlay: OverlayOfViews<P, A>,
    ) -> Self
    where
        A: 'static,
    {
        self.overlays.push(OverlayOpening {
            shown_when: overlay_shown_when(shown, name, props, overlay.set_up),
            close: Some(Sent::Action(overlay.close)),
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

fn overlay_shown_when<P: Copy + 'static, A: 'static>(
    shown: impl Property<bool>,
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> ShownWhen<A> {
    ShownWhen {
        shown: derived_for_kit("overlay shown", move || shown.read_with(|shown| *shown)),
        set_up: component_set_up_later(name, props, set_up),
    }
}
