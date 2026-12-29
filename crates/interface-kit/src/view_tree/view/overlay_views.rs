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

/// An overlay a view opens: the component it shows while a value is true, what the kit sends to close it, which one
/// of a single leaf names none of, and the platform sheet its views lie in, if they lie in one.
pub struct OverlayOpening<A> {
    pub shown_when: ShownWhen<A>,
    pub close: Option<Sent<A>>,
    pub sheet: Option<SheetOpening>,
}

/// What a view asks of the platform sheet that its component lies in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetOpening {
    pub height: f32,
    pub page_behind: PageBehindSheet,
}

/// What a person can do on the page behind a platform sheet while the sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageBehindSheet {
    /// Everything they can without the sheet.
    InReach,
    /// Only scroll it: a press there reaches no view, and the host is told a control lies there that lets pans begin
    /// ([`host_contract::HitKind::ControlLettingPans`]).
    OnlyScrolls,
}

/// A component of several views opened as an overlay, and the action that closes it.
#[derive(Debug)]
pub struct OverlayOfViews<P, A> {
    /// Sets up the component, as [`component`] does.
    pub set_up: fn(P) -> View<A>,
    /// The action the kit sends to close the overlay, which turns the value that shows it false.
    pub close: A,
}

/// A component of several views shown in a sheet of the platform's, how tall the sheet is, what the page behind it
/// takes, and the action that closes it.
#[derive(Debug)]
pub struct PlatformSheet<P, A> {
    /// Sets up the component, as [`component`] does.
    pub set_up: fn(P) -> View<A>,
    /// The height the views want inside the sheet, in pixels, without what the platform adds.
    pub height: f32,
    /// What the person can do on the page behind the sheet.
    pub page_behind: PageBehindSheet,
    /// The action the kit sends when the person dismissed the sheet or pressed Escape, which turns the value that
    /// shows it false.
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
            sheet: None,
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
            sheet: None,
        });
        self
    }

    /// The view showing the component `sheet` sets up in a sheet of the platform's while a property's value is true, on
    /// a host that shows sheets, and nothing on any other (`docs/design/platform-sheet.md`).
    ///
    /// The component is an overlay of views as [`Self::overlay_of_views`] opens one, laid out over the sheet area
    /// instead of the app area, as are the overlays its own views open. A press on the app area leaves the sheet open,
    /// and reaches what lies there as `sheet` says of the page behind. The kit asks the host for the sheet and sets the
    /// component up once the host has said how much room it has; when the value turns false the component goes at once,
    /// since the platform moves the sheet away with the picture it has. Of several whose values are true, the first in
    /// tree order is shown.
    #[must_use]
    pub fn platform_sheet<P: Copy + 'static>(
        mut self,
        shown: impl Property<bool>,
        name: &'static str,
        props: P,
        sheet: PlatformSheet<P, A>,
    ) -> Self
    where
        A: 'static,
    {
        self.overlays.push(OverlayOpening {
            shown_when: overlay_shown_when(shown, name, props, sheet.set_up),
            close: Some(Sent::Action(sheet.close)),
            sheet: Some(SheetOpening {
                height: sheet.height,
                page_behind: sheet.page_behind,
            }),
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

    /// The view sending `action` at a secondary press on it, wherever on it that is, unless a view over it takes the
    /// secondary press first, as an item of a menu does, which either button chooses.
    #[must_use]
    pub fn on_secondary_press_anywhere(mut self, action: A) -> Self
    where
        A: Clone + 'static,
    {
        self.on_secondary_press = Some(Rc::new(move |_| Sent::Action(action.clone())));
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
