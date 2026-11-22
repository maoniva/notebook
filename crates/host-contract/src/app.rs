use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Scale, Scaling, Size};

use crate::{HostEvent, HostRequest, HostTime, TextInputDocument, ThreadWaker, WindowPlace};

/// The app's side of the contract, which a host runs.
///
/// Every call comes from the host's main thread, and never from inside another call to the app. After every call
/// the host takes the app's queued requests with [`App::drain_requests`]. A boxed app is an app too, so a host
/// can hold one whose type it learns only at run time.
pub trait App {
    /// Takes one event from the host, and says whether the app used it.
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome;

    /// Draws a frame of the whole app area.
    fn draw_frame(&mut self, request: FrameRequest) -> Frame;

    /// The text input document of whatever has the keyboard's focus, or `None` when nothing that takes text has it.
    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument>;

    /// The text input document, as [`App::text_input`] gives it, for the platform to read and change at `now`.
    ///
    /// The platform's text input calls carry no time, so a host asks for the document this way, and a change made
    /// through it is timed at `now`, as a change an event at `now` made would be. The default ignores the time.
    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        let _ = now;
        self.text_input()
    }

    /// What lies under a point of the app area.
    fn hit_kind(&self, point: Point) -> HitKind;

    /// Moves every request the app queued since the last drain onto the end of `requests`, oldest first.
    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>);

    /// Where the host should open its window, asked once before the window exists and before any event; `None`
    /// leaves it to the host. A host with no window of its own never asks.
    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        None
    }

    /// Takes the waker any of the app's threads may call to be woken on the main thread, given once by the host
    /// before [`HostEventKind::Started`](crate::HostEventKind::Started).
    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        let _ = waker;
    }
}

impl<T: App + ?Sized> App for Box<T> {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        (**self).handle_event(event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        (**self).draw_frame(request)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        (**self).text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        (**self).text_input_at(now)
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        (**self).hit_kind(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        (**self).drain_requests(requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        (**self).window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        (**self).wake_from_threads_with(waker);
    }
}

/// Whether the app used an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventOutcome {
    /// The app used the event.
    Handled,
    /// The app did not use the event. An ignored key goes back to the platform, or is typed if it has text.
    Ignored,
}

/// What lies under a point, for a host whose platform runs its own gestures over the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitKind {
    /// Text, which the platform's selection gestures may take.
    Text,
    /// A control of the app, such as a list marker, which takes a press and a hold but lets a swipe scroll.
    Control,
    /// The toolbar, which the platform's text gestures leave alone, and from which a finger's pan scrolls only a
    /// scroller laid over it, such as its row's, along its axis: never the notebook's under it.
    Toolbar,
    /// Nothing that takes a gesture.
    Background,
}

/// The host asking for a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameRequest {
    /// When the frame is expected to reach the screen, or the host's current time when it cannot tell.
    pub time: HostTime,
}

/// One drawn frame: a display list of the whole app area, and the area it was drawn for.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The size of the app area the frame was drawn for.
    pub size: Size,
    /// The scale of the app area the frame was drawn for.
    pub scale: Scale,
    /// What to draw, starting with the background over the whole app area.
    pub display_list: DisplayList,
    /// Where and how a host whose [`HostAbilities::paste_control`](crate::HostAbilities) is
    /// [`PasteControl::Platform`](crate::PasteControl::Platform) lays the platform's own paste control, or `None`
    /// when there is none to lay or none of it would show. Other hosts ignore it.
    pub paste_control: Option<PlatformPasteControl>,
    /// What of the frame lies over the selection, for a host whose [`HostAbilities::draws_selection`](crate::HostAbilities)
    /// draws the selection in views of its own laid over the frame, or `None` when nothing does. The host shows its
    /// selection beneath it, as it would show beneath the app's drawing. Other hosts ignore it.
    pub selection_cover: Option<SelectionCover>,
}

/// What of a frame lies over the selection a host draws over the frame, such as the toolbar's glass: the host lets
/// as much of its selection show at each point as the cover leaves clear there.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionCover {
    /// The rectangle of the app area outside which the cover's items draw nothing, its shadows included.
    pub rect: Rect,
    /// The cover drawn whole, at its whole size: at each point, its opacity is how much of the selection it hides.
    pub items: DisplayList,
    /// How much of the cover is drawn, as the toolbar it belongs to fades: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// How the cover is drawn smaller or larger about a point of the app area, as the toolbar it belongs to grows in
    /// or shrinks away: its rectangle and items are where they are at its whole size, and the scaling moves them.
    pub scaling: Scaling,
}

/// The platform's own paste control as a frame lays it: where, and in the colours the app draws its own words with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformPasteControl {
    /// Where it goes, and what clips it.
    pub place: ClippedPlace,
    /// The colour of its word.
    pub ink: Colour,
    /// The colour behind its word, opaque, since a platform may draw a see-through one as black.
    pub fill: Colour,
    /// How much of it shows, as the toolbar it lies on fades: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// How it is drawn smaller or larger, about a point of the app area, as the toolbar it lies on grows in or
    /// shrinks away, so that it stays in its place on the toolbar: its place and its clip are where they are at its
    /// whole size, and the scaling moves them, with the control, as the app draws the toolbar.
    pub scaling: Scaling,
    /// It takes a press. Until the toolbar it lies on has come wholly, and while it goes, it takes none, and a press
    /// there goes where it would without the control.
    pub takes_presses: bool,
}

/// Where a view of the platform's goes over the app's drawing, in the app area: the whole rectangle it takes, and
/// the rounded rectangle that clips it, outside which none of it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClippedPlace {
    /// The whole rectangle the view takes, perhaps partly outside the clip.
    pub rect: Rect,
    /// The rectangle the view is clipped to.
    pub clip: Rect,
    /// The radius of the clip's corners.
    pub clip_corner_radius: f32,
}
