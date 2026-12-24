use reactive_values::{derived_for_kit, scope};

use crate::view_tree::property::Property;
use crate::view_tree::style::Style;
use crate::view_tree::view::{ShownWhen, View};

/// A component: the plain function `set_up`, given `props`, set up once in a scope of its own named `name`, which is
/// dropped with the view it returns. The view is named `name` unless the set-up named it.
#[must_use]
pub fn component<A, P: Copy + 'static>(
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> View<A> {
    component_set_up_by(name, || set_up(props))
}

/// The component [`component`] makes, set up by a closure of the kit's.
pub fn component_set_up_by<A>(name: &'static str, set_up: impl FnOnce() -> View<A>) -> View<A> {
    let (mut view, owner) = scope(name, set_up);
    if view.named_by_builder {
        view.name = name;
        view.named_by_builder = false;
    }
    view.scope_owners.push(owner);
    view
}

/// A view that holds the component `set_up`, as [`component`] sets it up, while a property's value is true.
///
/// The component is set up when the value becomes true, in a scope inside the one this view was built in, and dropped
/// with its scope when the value becomes false.
#[must_use]
pub fn shown_when<A: 'static, P: Copy + 'static>(
    shown: impl Property<bool>,
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> View<A> {
    shown_when_set_up_by(shown, component_set_up_later(name, props, set_up))
}

/// What sets up the component [`component`] makes, each time it is called.
pub fn component_set_up_later<A: 'static, P: Copy + 'static>(
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> Box<dyn Fn() -> View<A>> {
    Box::new(move || component(name, props, set_up))
}

/// The view [`shown_when`] makes, whose component a closure of the kit's sets up.
pub fn shown_when_set_up_by<A: 'static>(
    shown: impl Property<bool>,
    set_up: impl Fn() -> View<A> + 'static,
) -> View<A> {
    let mut view = View::new("shown when", Style::COLUMN, Vec::new());
    view.shown_when = Some(ShownWhen {
        shown: derived_for_kit("shown when", move || shown.read_with(|shown| *shown)),
        set_up: Box::new(set_up),
    });
    view
}
