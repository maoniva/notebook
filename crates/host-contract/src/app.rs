use drawing::DisplayList;
use geometry::{Point, Rect, Scale, Size};

use crate::{
    HeldRow, HeldRowId, HostEvent, HostRequest, HostTime, PointerId, ScrollerName, SheetFrame,
    TextInputDocument, ThreadWaker, WindowPlace,
};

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

    /// Whether something over the text takes a key that types before the text does, such as an open menu, whose keys
    /// choose among its items.
    ///
    /// A host whose platform's text input system sees typing first gives the app the key instead. By default nothing
    /// takes it.
    fn takes_keys_before_text_input(&self) -> bool {
        false
    }

    /// What lies under a point of the app area.
    fn hit_kind(&self, point: Point) -> HitKind;

    /// Whether a finger that goes down on a view of the platform's at a point of the app area is that view's, rather
    /// than one of the app's own views' that takes it and lies over the view there. What only draws over the view, such
    /// as a fade, leaves it the finger. A host asks only where it laid a view at a slot that takes presses, other
    /// than the selection views. An app may answer as it likes elsewhere, and the kit's says the finger is the app's. By
    /// default it is the platform view's.
    fn leaves_finger_to_platform_view(&self, _point: Point) -> bool {
        true
    }

    /// Whether only paper lies under a point of the app area, beside the text or on a sidebar's own surface too, so
    /// that a host whose title bar lies over the app area may move the window by a press there. [`App::hit_kind`] says
    /// more of such a point, as a tap beside the text places the caret. By default it is bare where that answers
    /// [`HitKind::Background`].
    fn is_bare_paper(&self, point: Point) -> bool {
        self.hit_kind(point) == HitKind::Background
    }

    /// The row the platform may lift from its list, on a host whose [`HostAbilities::held_rows`] is
    /// [`HeldRows::LiftedByPlatform`]: the one a finger rests on, whose menu opens if the finger stays. `None` when
    /// there is none, as once the finger has moved away, and by default. The host follows it with
    /// [`Self::place_of_row`] and tells of it with [`HostEventKind::HeldRowLifted`] and
    /// [`HostEventKind::LiftedRowBack`].
    ///
    /// [`HostAbilities::held_rows`]: crate::HostAbilities::held_rows
    /// [`HeldRows::LiftedByPlatform`]: crate::HeldRows::LiftedByPlatform
    /// [`HostEventKind::HeldRowLifted`]: crate::HostEventKind::HeldRowLifted
    /// [`HostEventKind::LiftedRowBack`]: crate::HostEventKind::LiftedRowBack
    fn held_row(&self) -> Option<HeldRow> {
        None
    }

    /// Where a row that [`Self::held_row`] gave lies in the app area as of the last frame, whether or not the frame
    /// drew it, or `None` once it has left its list or lies so far out of sight that the list keeps no view of it, and
    /// by default.
    fn place_of_row(&self, _row: HeldRowId) -> Option<Rect> {
        None
    }

    /// How the app's contest between gestures stands for a finger that is down, for a host whose platform runs gestures
    /// of its own beside it (`docs/design/gestures.md`, "The platform's gestures"). By default the app has none, so the
    /// finger is left to the platform.
    fn contest_of_finger(&self, _finger: PointerId) -> ContestOfFinger {
        ContestOfFinger::LeftToThePlatform
    }

    /// Whether the scroller named `scroller` may take a finger that goes down at a point of its region. It may not where
    /// an overlay or the toolbar of the app's lies over it and keeps the finger, though it may take one from an overlay
    /// or a toolbar it is part of itself (`docs/design/gestures.md`, "The contest"). By default it may.
    fn scroller_may_take_finger(&self, _point: Point, _scroller: ScrollerName) -> bool {
        true
    }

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

    /// The display list numbered `number`, counted from 0, of those the host's renderer warms up with: views the
    /// app draws, at the app area's size, which the renderer draws off the screen so that a later frame showing
    /// them needs nothing prepared. `None` past the last. A host asks for them in order, one at a time while the app
    /// is idle, after its first frame is presented. The default has none.
    fn warm_up_display_list(&mut self, number: usize) -> Option<DisplayList> {
        let _ = number;
        None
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

    fn takes_keys_before_text_input(&self) -> bool {
        (**self).takes_keys_before_text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        (**self).hit_kind(point)
    }

    fn leaves_finger_to_platform_view(&self, point: Point) -> bool {
        (**self).leaves_finger_to_platform_view(point)
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        (**self).is_bare_paper(point)
    }

    fn held_row(&self) -> Option<HeldRow> {
        (**self).held_row()
    }

    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> {
        (**self).place_of_row(row)
    }

    fn scroller_may_take_finger(&self, point: Point, scroller: ScrollerName) -> bool {
        (**self).scroller_may_take_finger(point, scroller)
    }

    fn contest_of_finger(&self, finger: PointerId) -> ContestOfFinger {
        (**self).contest_of_finger(finger)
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

    fn warm_up_display_list(&mut self, number: usize) -> Option<DisplayList> {
        (**self).warm_up_display_list(number)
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

/// How the app's contest between gestures stands for a finger that is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContestOfFinger {
    /// A gesture of the app's may still win. The pan of a platform scroller waits for it, and the platform's other
    /// gestures do not: when one of them begins, the host cancels the finger ([`PointerPhase::Cancel`]).
    ///
    /// [`PointerPhase::Cancel`]: crate::PointerPhase::Cancel
    Undecided,
    /// A gesture of the app's won, and keeps the finger from the platform's until it lifts.
    Won,
    /// No gesture of the app's keeps the finger from the platform's, whose gestures wait for nothing. One that takes two
    /// fingers may still be deciding though this one has gone the drag distance, since a second may never come. So this can
    /// turn into [`Won`](Self::Won) while no gesture of the platform's has begun.
    LeftToThePlatform,
}

/// What lies under a point, for a host whose platform runs its own gestures over the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitKind {
    /// Text, which the platform's selection gestures may take.
    Text,
    /// Text whose tap the app answers itself, such as a misspelled word it offers spellings for. The platform's gesture
    /// for a single tap does not begin there, so the platform shows no menu of its own, and its other gestures over the
    /// text may take a finger there as on [`HitKind::Text`]. The app is sent the touch as it is one there.
    TextTakingTaps,
    /// A selection handle of the platform's, or near one, wherever it lies: over the text, the paper or a list marker.
    /// The platform's selection gestures may take a finger there, and nothing else does: no scroller's pan begins
    /// there. The app is still sent the touch, as it is one on [`HitKind::Text`], so that what a press elsewhere closes
    /// closes.
    SelectionHandle,
    /// A control of the app, such as a list marker. While the app holds a finger whose press it took there, the pan of
    /// the window's first scroller, the notebook's, does not begin. On the platform a child scroller's pan, such
    /// as the note list's, still takes the finger, and the press is then cancelled.
    Control,
    /// A control of the app that scrolls with the content it lies in, such as a date line of a note info header, and
    /// keeps no finger from its scroller: a finger's pan that starts there scrolls as one from the content beside it
    /// does, and the press the control had taken is cancelled.
    ControlLettingPans,
    /// The toolbar, or the spelling bar, which the platform's text gestures leave alone, and from which a finger's pan
    /// scrolls only a scroller laid over it, such as its row's, along its axis: never the notebook's under it.
    Toolbar,
    /// A surface of the app that lies over scrollers and scrolls none of them, such as the header of a sheet that a
    /// finger drags down by: no scroller's pan begins there, so no scroller takes the finger from the app and its moves
    /// keep coming.
    KeepsPans,
    /// Nothing that takes a gesture.
    Background,
}

impl HitKind {
    /// Whether the platform's own gestures over the text may take a finger that goes down here, but for its gesture for
    /// a single tap on [`Self::TextTakingTaps`].
    #[must_use]
    pub const fn lets_text_gestures_begin(self) -> bool {
        matches!(
            self,
            Self::Text | Self::TextTakingTaps | Self::SelectionHandle
        )
    }
}

/// The host asking for a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameRequest {
    /// When the frame is expected to reach the screen, or the host's current time when it cannot tell.
    pub time: HostTime,
}

/// One drawn frame: a display list of the whole app area, and the area it was drawn for.
///
/// The list holds a [`PlatformViewSlot`](drawing::PlatformViewSlot) where a view of the platform's goes, which only a
/// host whose [`HostAbilities`](crate::HostAbilities) say it has that view is given: the selection views on a host
/// that [`draws_selection`](crate::HostAbilities), and the paste control on one whose
/// [`paste_control`](crate::HostAbilities) is [`PasteControl::Platform`](crate::PasteControl::Platform), and a segmented
/// control on one whose [`segmented_controls`](crate::HostAbilities) is
/// [`SegmentedControls::Platform`](crate::SegmentedControls::Platform). A host draws the list onto a main surface
/// under those views, and onto upper surfaces what lies over one of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The size of the app area the frame was drawn for.
    pub size: Size,
    /// The scale of the app area the frame was drawn for.
    pub scale: Scale,
    /// What to draw, starting with the background over the whole app area, with the slots of the platform's views.
    pub display_list: DisplayList,
    /// What to draw in the sheet area while a platform sheet shows, with the slots of the platform's views that lie
    /// there. `None` leaves the sheet the picture and the slots it has.
    pub sheet: Option<SheetFrame>,
}
