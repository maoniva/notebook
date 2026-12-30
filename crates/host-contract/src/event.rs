use std::time::Duration;

use geometry::Point;

use crate::{
    HeldRowId, HostState, KeyEvent, PointerEvent, RequestId, ScrollEvent, ScrollerName,
    ServiceResult, SlotKey, TextCommand, WindowPlace,
};

/// A time on the host's clock: how long since the host started. It is monotonic and never the wall clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HostTime(pub Duration);

/// One event from the host, with the time the host tells the app of it.
#[derive(Clone, Debug, PartialEq)]
pub struct HostEvent {
    /// When the host tells the app of it. A pointer may have done it a little before:
    /// [`PointerEvent::done_at`](crate::PointerEvent::done_at).
    pub time: HostTime,
    /// What happened.
    pub kind: HostEventKind,
}

/// What happened, in one event from the host.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEventKind {
    /// Always the first event, once the window and its drawing target exist.
    Started(HostState),
    /// Some part of what the host reports changed. The whole state comes again.
    StateChanged(HostState),
    /// The app is leaving the screen, coming back, or being asked to close.
    Lifecycle(Lifecycle),
    /// The window gained (`true`) or lost (`false`) the keyboard's focus.
    WindowFocus(bool),
    /// The time the app asked for with [`HostRequest::WakeAt`](crate::HostRequest::WakeAt) has come.
    Wake,
    /// A thread of the app's called the [`ThreadWaker`](crate::ThreadWaker) the host gave it, once or more since the
    /// last such event.
    WokenByThread,
    /// A mouse, a finger or a pen.
    Pointer(PointerEvent),
    /// A key went down or up.
    Key(KeyEvent),
    /// Scrolling input, from a host that does not own a scroller.
    Scroll(ScrollEvent),
    /// The person or the platform's momentum moved a scroller of the host's.
    ScrollerMoved {
        /// Which scroller, one that lives.
        scroller: ScrollerName,
        /// How far the scroller is moved from its start. It may lie outside the extent while the platform bounces.
        scroller_offset: f64,
        /// What is moving the scroller.
        motion: ScrollerMotion,
    },
    /// A named editing command from the platform's input system.
    TextCommand(TextCommand),
    /// The platform would show its own edit menu now, as it does when the person selects text or taps the caret
    /// where it already is. A host whose [`HostAbilities::edit_menu`](crate::HostAbilities) is
    /// [`EditMenu::OnRequest`](crate::EditMenu::OnRequest) sends this in place of showing it.
    /// Beside a field in the platform sheet it shows the menu and sends nothing.
    EditMenuWanted {
        /// It follows a short tap that left the selection as it was, such as a tap on the caret in place.
        after_tap_in_place: bool,
    },
    /// A finger began dragging the selection by a gesture of the platform's, on a host whose
    /// [`HostAbilities::handles_selection_gestures`](crate::HostAbilities) is set: a selection handle at its first
    /// movement, or the loupe of a long press. The platform moves the selection through the text input document while
    /// it lasts, edge scrolling included, until [`HostEventKind::PlatformSelectionDragEnded`].
    PlatformSelectionDragStarted,
    /// The finger that dragged the selection lifted, or the platform took it away.
    PlatformSelectionDragEnded,
    /// The keyboard began floating the caret, as the person holds its space bar and drags, on a host whose
    /// [`HostAbilities::handles_selection_gestures`](crate::HostAbilities) is set. The platform moves the selection a
    /// character at a time through the text input document while it lasts, until
    /// [`HostEventKind::KeyboardCaretFloatEnded`]; it is not a drag of the selection, and the platform's edit menu
    /// stays as it was.
    KeyboardCaretFloatStarted,
    /// The finger on the keyboard lifted, and the caret no longer floats.
    KeyboardCaretFloatEnded,
    /// The platform ended the text input the app started, as when the person dismisses the on-screen keyboard wholly,
    /// and draws no caret or selection of its own any more. The app has not stopped text input: a tap on the text takes
    /// it up again. A host sends this from what its platform says of the text input and never from the keyboard's
    /// height, which a hardware keyboard leaves at none, and does not send it after the app's own
    /// [`TextInputRequest::Stop`](crate::TextInputRequest::Stop). As text input is taken up again with a caret, the
    /// host sets that caret anew through the text input document, so that the app knows it is drawn again.
    TextInputEnded,
    /// The person pressed the platform's own paste control, laid where the last frame's slot for it
    /// ([`PlatformView::PasteControl`](crate::PlatformView::PasteControl)) said, on a host whose
    /// [`HostAbilities::paste_control`](crate::HostAbilities) is [`PasteControl::Platform`](crate::PasteControl). The
    /// platform lets the app read the clipboard for this paste without asking the person, as for its own paste
    /// command.
    PlatformPasteControlPressed,
    /// The person chose a segment in one of the platform's own segmented controls, laid where the last frame's slot for
    /// it ([`PlatformView::SegmentedControl`](crate::PlatformView::SegmentedControl)) said. The next frame's slot says
    /// what is chosen then, which the control shows, also where the app kept the choice as it was. The
    /// app does nothing with a choice in a control the last frame did not lay taking presses, or under an open dialog.
    PlatformSegmentChosen {
        /// The key of the control's slot.
        control: SlotKey,
        /// The place of the segment among the control's, from 0.
        segment: usize,
    },
    /// The person dismissed the platform sheet, or the platform took it away or could not show it, and it is gone: the
    /// state the app was sent last has none. It does not follow the app's own
    /// [`HostRequest::CloseSheet`](crate::HostRequest::CloseSheet).
    SheetDismissed,
    /// The platform lifts the row [`App::held_row`](crate::App::held_row) gave from its list, since the finger stayed
    /// on it, and shows its menu beside it. The app asks for that menu with
    /// [`ServiceRequest::ShowMenu`](crate::ServiceRequest::ShowMenu) in this call or in the frame the host draws right
    /// after it, and leaves the row out of what it draws until [`HostEventKind::LiftedRowBack`]. When it asks for none,
    /// no menu shows and the row goes back.
    HeldRowLifted {
        /// Which row it is.
        id: HeldRowId,
        /// Where in the app area the finger is held.
        at: Point,
    },
    /// The platform puts the lifted row back in its list, or the row is gone with it, so the app draws it again. What
    /// the platform still shows of it fades over what the app draws.
    LiftedRowBack,
    /// The text in the field of an alert the platform shows changed, however the person changed it. The app answers
    /// with [`HostRequest::AlertFieldChecked`](crate::HostRequest::AlertFieldChecked) among the requests of this call.
    AlertTextChanged {
        /// The [`ServiceRequest::ShowAlert`](crate::ServiceRequest::ShowAlert) that asked for the alert.
        alert: RequestId,
        /// All the text the field holds now.
        text: String,
    },
    /// The reply to a host service request.
    ServiceReply {
        /// The id the request was sent with.
        id: RequestId,
        /// What the service did.
        result: ServiceResult,
    },
    /// The window's place, sent once after [`HostEventKind::Started`] and again whenever it changes.
    WindowPlaced(WindowPlace),
    /// The person chose an item of the menu bar the app set with
    /// [`HostRequest::SetMenuBar`](crate::HostRequest::SetMenuBar), by the pointer or by its key.
    MenuBarItemChosen {
        /// The action the item names, as the app gave it.
        action: String,
    },
}

/// The app leaving the screen, coming back, or being asked to close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lifecycle {
    /// The app is about to leave the screen. The host may be stopped after this without another event.
    Background,
    /// The app is back on the screen.
    Foreground,
    /// The person asked to close the window. The host closes only once the app sends
    /// [`HostRequest::Close`](crate::HostRequest::Close).
    CloseRequested,
}

/// What is moving a scroller the host owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollerMotion {
    /// The person is dragging it.
    Dragging,
    /// It moves on after the person let go.
    Decelerating,
    /// It moves to reveal something, as the app asked.
    Animating,
    /// It has stopped.
    Settled,
}
