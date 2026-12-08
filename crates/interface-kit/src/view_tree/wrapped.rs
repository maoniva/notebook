use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest, HostTime, TextInputDocument};
use reactive_values::Reactive;

use crate::describing::{ControlDescriptions, ControlId};
use crate::keyboard_focus::FocusCause;

/// Where the kit's keyboard focus is, as a wrapped control is told after each event and before each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusSeen {
    /// The control that has the focus: the root's own id while it is on the main control.
    pub focused: ControlId,
    /// Whether the kit draws the ring around it: a key moved or used the focus since the pointer last pressed, and it
    /// is not on the main control.
    pub ring_shows: bool,
}

/// Where a wrapped control asks the kit to move the keyboard's focus, as the app moves it to a field when search
/// opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusRequest {
    /// To `control`, which a view describes or is about to: a control that no view describes yet waits for one that
    /// does, and a control that is disabled leaves the focus where it was.
    MoveTo {
        /// The control the focus moves to.
        control: ControlId,
        /// What moved it, which says whether the ring shows.
        cause: FocusCause,
    },
    /// Back to the control the focus was on at start: the view marked focused at start, or else the main control. A
    /// view focused at start that no view describes any more, or that is disabled, leaves the focus where it was.
    BackToStart {
        /// What moved it, which says whether the ring shows.
        cause: FocusCause,
    },
}

/// What a wrapped control is told of the views beside it after each event and before each frame, while an app's
/// screens are partly views and partly wrapped controls.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewsSeen {
    /// What the views describe, in tree order, in the app area.
    pub descriptions: ControlDescriptions,
    /// Where the kit's keyboard focus is and whether it shows, every time, wherever it moved from.
    pub focus: FocusSeen,
    /// The control a view took the keyboard's focus to during the event, such as by a press on a text field, or
    /// `None` when no view moved it.
    pub focused_by_views: Option<ControlId>,
}

/// One of today's controls, held by a view of the tree while the interface moves onto it.
///
/// It is offered every pointer and scroll event before the views, wherever the point lies, so it ignores a point
/// outside its own size. Its descriptions and its scrollers' regions are moved into the app area by the kit; its text
/// input document's places are not, so its view must sit at the app area's origin while it has the keyboard's focus.
///
/// It draws again in every frame, from plain fields that no graph tracks, so the check for missed reads passes over
/// it. It goes, with the controls, once every screen is a view (`docs/design/components.md`, "The kit's views").
pub trait WrappedControl: Any {
    /// Takes one host event, before the views under it, and says how the event ended if it settled it, used or not, as
    /// a dialog settles every input while it shows; `None` offers it on, to the controls and views under it.
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome>;

    /// Moves its animations on to `time`, before a frame is drawn.
    fn advance(&mut self, time: HostTime) {
        let _ = time;
    }

    /// Draws it, in the coordinates of its view.
    fn draw(&mut self, display_list: &mut DisplayList);

    /// What lies under `point`, in the coordinates of its view.
    fn hit_kind(&self, point: Point) -> HitKind;

    /// The text input document of whatever in it has the keyboard's focus.
    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        None
    }

    /// Moves the requests it queued onto the end of `requests`, oldest first.
    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>);

    /// Adds what it shows to `descriptions`.
    fn describe(&self, descriptions: &mut ControlDescriptions) {
        let _ = descriptions;
    }

    /// Takes what the views beside it describe and whether one of them took the keyboard's focus, as an app whose
    /// wrapped controls keep the keyboard's focus needs, after each event and before each frame.
    fn follow_views(&mut self, views: &ViewsSeen) {
        let _ = views;
    }

    /// Where it asks the kit to move the keyboard's focus. The kit takes it each time it tells the wrapped controls of the
    /// views, after each event and before each frame, once before telling them and once after, and once more after an
    /// event's actions are applied. The kit moves the focus, follows the text input to it and tells the controls the new
    /// focus. `None` asks nothing. Requests from several wrapped controls are applied in tree order, so the last usable one
    /// wins. A `MoveTo` whose control no view describes yet is kept and applied once a view describes it, within the same
    /// event when an action of that event shows it; when it starts to wait the kit asks for a frame, and it ends when a
    /// newer request replaces it or when the first frame drawn after the one it was taken in still shows no such view, or,
    /// for a request made while actions are applied in an event that does not lay the tree out again, the frame after the
    /// one that first tries it. A wrapped control whose [`Self::keyboard_focus`] names a control overrides its own request:
    /// the kit's focus follows that control once the wrapped controls are told.
    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        None
    }

    /// The control it holds the keyboard's focus on, for an app whose wrapped controls keep the keyboard's focus and
    /// its order: the kit's focus follows it, so that the keys reach a view it names. `None` leaves the kit's focus to
    /// itself.
    fn keyboard_focus(&self) -> Option<ControlId> {
        None
    }
}

struct SharedCell<T>(Rc<RefCell<T>>);

impl<T> Clone for SharedCell<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for SharedCell<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A handle to what an app's wrapped controls share with the app while its screens are wrapped: one of today's
/// controls reaches the rest of the app's state through it, as it did before the tree.
///
/// It is made with the model's values, in the root's scope, and the root's set-up hands each wrapped control the
/// shared state. A value of the graph holds data, not shared state, so it is the kit's own, and it goes with the
/// wrapped control.
pub struct WrappedShared<T: 'static> {
    shared: Reactive<SharedCell<T>>,
}

impl<T> Clone for WrappedShared<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for WrappedShared<T> {}

impl<T> std::fmt::Debug for WrappedShared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WrappedShared")
            .field("shared", &self.shared)
            .finish()
    }
}

impl<T: 'static> WrappedShared<T> {
    /// The handle named `name` to `shared`, made in the current scope. Panics outside a set-up.
    #[track_caller]
    #[must_use]
    pub fn new(name: &'static str, shared: Rc<RefCell<T>>) -> Self {
        Self {
            shared: Reactive::new_for_kit(name, SharedCell(shared)),
        }
    }

    /// The shared state, for a wrapped control to keep.
    #[track_caller]
    #[must_use]
    pub fn get(self) -> Rc<RefCell<T>> {
        self.shared.get_untracked_for_kit().0
    }
}
