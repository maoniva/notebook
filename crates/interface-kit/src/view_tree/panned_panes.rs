use std::rc::Rc;

use host_contract::{HostTime, PointerEvent};

use crate::panes::PanesPlace;
use crate::view_tree::property::Property;
use crate::view_tree::sent::{Sent, SentMap};
use crate::view_tree::view::{OnPointer, View};

/// What the kit keeps of a panes view, from its builder through its mounted node to the kit app while a finger is on
/// the panes: where the panes lie and what it does with a finger, once it is panned by one.
pub struct PanesParts<A> {
    pub place: PanesPlace,
    pub finger_pan: Option<PanesFingerPan<A>>,
}

/// What a panes view panned by a finger asks and sends: whether a touch going down may become a pan, what it sends as
/// a pan starts, given the finger's event and its time, and what it sends as the panes settle on a pane.
pub struct PanesFingerPan<A> {
    pub may_pan: Rc<dyn Fn() -> bool>,
    pub on_pan_started: OnPointer<A>,
    pub on_settled: Rc<dyn Fn(usize, HostTime) -> Sent<A>>,
}

impl<A> Clone for PanesParts<A> {
    fn clone(&self) -> Self {
        Self {
            place: self.place,
            finger_pan: self.finger_pan.clone(),
        }
    }
}

impl<A> Clone for PanesFingerPan<A> {
    fn clone(&self) -> Self {
        Self {
            may_pan: Rc::clone(&self.may_pan),
            on_pan_started: Rc::clone(&self.on_pan_started),
            on_settled: Rc::clone(&self.on_settled),
        }
    }
}

impl<B: 'static> PanesParts<B> {
    /// The parts, what they send of type `B` mapped into `A` at a boundary.
    pub fn across<A: 'static>(self, map: &SentMap<B, A>) -> PanesParts<A> {
        PanesParts {
            place: self.place,
            finger_pan: self.finger_pan.map(|finger| {
                let PanesFingerPan {
                    may_pan,
                    on_pan_started,
                    on_settled,
                } = finger;
                let (started_map, settled_map) = (map.clone(), map.clone());
                PanesFingerPan {
                    may_pan,
                    on_pan_started: Rc::new(move |pointer, time| {
                        started_map.sent(on_pan_started(pointer, time))
                    }),
                    on_settled: Rc::new(move |pane, time| settled_map.sent(on_settled(pane, time))),
                }
            }),
        }
    }
}

impl<A: 'static> View<A> {
    /// The [`panes`](crate::panes) view taking a finger's pan itself, offered each of a finger's events before the
    /// views under it.
    ///
    /// A touch may become a pan as it goes down where `may_pan`, a value the app writes, says so, unless it goes down
    /// on a view whose hit kind is [`host_contract::HitKind::Toolbar`] or
    /// [`host_contract::HitKind::SelectionHandle`]. A touch the views give to a view's press, which sends its action as
    /// the touch goes down, never pans either; a list's row, or a view that sends its action on the release
    /// ([`View::on_release`]), held as the touch goes down, does not refuse it, and a pan lets go of it. A pan starts
    /// once the finger has gone 12 from where it went down, further sideways than up or down; from then on the
    /// view takes the finger's events, moves the panes with it, and sends `on_pan_started` of the event that started
    /// it. A finger that leans into a list row's swipe before then is left to the row, unless it went down on a pane
    /// the panes were leaving, and so is a finger held on the row, or resting on a menu's button, until its menu opens.
    /// When the finger lifts, the panes head for a resting place, as [`PanesPlace`](crate::PanesPlace) says, and the
    /// view sends `on_settled` of the pane they settle on and the lift's time. A touch while the panes settle holds
    /// them. Once the platform drags the selection ([`host_contract::HostEventKind::PlatformSelectionDragStarted`]),
    /// the view lets go of the finger: panes it had moved go back to the pane they showed, and it sends `on_settled` of
    /// that pane.
    ///
    /// # Panics
    ///
    /// On a view that is not a panes view.
    #[must_use]
    pub fn panned_by_finger(
        mut self,
        may_pan: impl Property<bool>,
        on_pan_started: fn(PointerEvent, HostTime) -> A,
        on_settled: fn(usize, HostTime) -> A,
    ) -> Self {
        self.panes
            .as_mut()
            .expect("only a panes view is panned by a finger")
            .finger_pan = Some(PanesFingerPan {
            may_pan: Rc::new(move || may_pan.read_with(|may| *may)),
            on_pan_started: Rc::new(move |pointer, time| {
                Sent::Action(on_pan_started(pointer, time))
            }),
            on_settled: Rc::new(move |pane, time| Sent::Action(on_settled(pane, time))),
        });
        self
    }
}
