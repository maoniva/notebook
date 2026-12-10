use std::rc::Rc;

use host_contract::{HostTime, PointerEvent};

use crate::describing::ControlDescriptions;
use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

impl<A: 'static> View<A> {
    /// The view following the pointer: it takes the pointer wherever it lies, and sends the action a plain function
    /// gives of each of the pointer's events, in the app area, that it is given. It is given a mouse's moves while the
    /// mouse is over it, and a leave once the mouse moves off it, which take nothing from the views under it; and a
    /// primary press on it, unless a view over it takes the pointer there, and every event of that pointer after it,
    /// wherever it goes, until the primary button lifts or the press is cancelled, another button's press and release
    /// among them, which it takes, as a bar of controls whose model holds its hover and its held control does. A press
    /// it takes hides the focus ring, as any press does.
    #[must_use]
    pub fn on_pointer(mut self, on_pointer: fn(PointerEvent, HostTime) -> A) -> Self {
        self.on_pointer = Some(Rc::new(move |pointer, time| {
            Sent::Action(on_pointer(pointer, time))
        }));
        self
    }

    #[must_use]
    pub(crate) fn on_pointer_answered(
        mut self,
        answer: impl Fn(PointerEvent, HostTime) -> A + Copy + 'static,
    ) -> Self {
        self.on_pointer = Some(Rc::new(move |pointer, time| {
            Sent::ToStore(Rc::new(move |_| Some(Sent::Action(answer(pointer, time)))))
        }));
        self
    }

    /// The root view sending the action a plain function gives of every pointer event the app is given that no open
    /// menu or dialog takes, before any view takes it, as the notebook's shell asks for the focus on a press. Only the
    /// root's is followed.
    #[must_use]
    pub fn on_any_pointer(mut self, on_any_pointer: fn(PointerEvent, HostTime) -> A) -> Self {
        self.on_any_pointer = Some(on_any_pointer);
        self
    }

    /// The view describing the controls a property gives, in its own coordinates, at its place in the tree, as the
    /// controls of a bar whose model describes them do; the one with the keyboard's focus is said to be focused.
    #[must_use]
    pub fn describe_from(mut self, described: impl Property<ControlDescriptions>) -> Self {
        self.described_from = Some(Box::new(move || described.read_with(Clone::clone)));
        self
    }
}
