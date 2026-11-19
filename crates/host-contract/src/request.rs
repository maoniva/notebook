use crate::HostTime;

/// Something the app asks of the host. The host takes requests after every call it makes to the app.
#[derive(Clone, Debug, PartialEq)]
pub enum HostRequest {
    /// A frame at the next screen refresh. Many before one refresh make one frame.
    Frame,
    /// One [`HostEventKind::Wake`](crate::HostEventKind::Wake) at or after this time. It replaces any earlier one.
    WakeAt(HostTime),
    /// The shape of the pointer over the app area.
    PointerShape(PointerShape),
    /// A change to text input.
    TextInput(TextInputRequest),
    /// A move of the scroller the host owns, with the full length that scrolls.
    SetScroller {
        /// The full length that scrolls.
        extent: f64,
        /// How far the scroller is moved from its start.
        offset: f64,
        /// Why the app moves it, which says how the host applies the move.
        reason: ScrollReason,
    },
    /// A host service, which the host answers later with exactly one
    /// [`HostEventKind::ServiceReply`](crate::HostEventKind::ServiceReply).
    Service {
        /// The app's id for the request, never used again.
        id: RequestId,
        /// What the app asks for.
        service: ServiceRequest,
    },
    /// Close the window, after [`Lifecycle::CloseRequested`](crate::Lifecycle::CloseRequested).
    Close,
}

/// The shape of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerShape {
    /// The ordinary arrow.
    Arrow,
    /// The text beam.
    Text,
    /// A pointing hand, over something that opens.
    Hand,
    /// An open hand, over something that can be dragged.
    Grab,
    /// A closed hand, while dragging.
    Grabbing,
}

/// Why the app moves the scroller, which says how the host applies the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollReason {
    /// The extent or the offset changed while the viewport anchor stayed where it was, as when heights above or
    /// below the viewport changed or the app area changed size. Applied at once, without stopping a drag or
    /// momentum in progress.
    KeepAnchor,
    /// The caret or a selection must come into view. Animated, in the platform's own way.
    Reveal,
    /// Opening at a saved place, or going to a place. Applied at once, stopping any motion.
    Jump,
}

/// A change to text input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextInputRequest {
    /// Text input is wanted, for this kind of text. Sent again while started, it changes the kind.
    Start(InputContentType),
    /// Nothing takes text any more.
    Stop,
    /// The app changed the text, the selection or where they sit on screen, other than through the document.
    Changed(InputChanges),
    /// The app needs the composition to end, keeping its text.
    EndComposing,
}

/// The kind of text being typed, which the platform's input system adapts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputContentType {
    /// The text may hold line breaks.
    pub multiline: bool,
    /// The input system may correct words.
    pub autocorrect: bool,
    /// The input system may mark misspelt words.
    pub spellcheck: bool,
    /// What the input system capitalizes on its own.
    pub capitalize: Capitalize,
    /// What the return key of an on-screen keyboard shows.
    pub return_key: ReturnKey,
}

/// What the input system capitalizes on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capitalize {
    /// Nothing.
    None,
    /// The first letter of each word.
    Words,
    /// The first letter of each sentence.
    Sentences,
}

/// What the return key of an on-screen keyboard shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReturnKey {
    /// A new line.
    NewLine,
    /// Done.
    Done,
}

/// What the app changed, other than through the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputChanges {
    /// The input text changed.
    pub text: bool,
    /// The selection changed.
    pub selection: bool,
    /// The text moved on screen.
    pub geometry: bool,
}

/// The app's id for a host service request. The app never uses one twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub u64);

/// A host service the app asks for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ServiceRequest {
    /// Put this on the clipboard. Answered with [`ServiceResult::ClipboardWritten`].
    WriteClipboard(ClipboardContent),
    /// Read the clipboard. Answered with [`ServiceResult::ClipboardRead`].
    ReadClipboard,
    /// Play a haptic now. Asked only of a host whose [`HostAbilities::haptics`](crate::HostAbilities) is
    /// [`Haptics::Played`](crate::Haptics::Played). Answered with [`ServiceResult::HapticPlayed`].
    PlayHaptic(Haptic),
}

/// A haptic, named for what the person's gesture did, so each host plays the feel its platform gives that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Haptic {
    /// A gesture went past the distance from which letting go acts.
    Armed,
    /// The gesture came back inside that distance, so letting go will do nothing.
    Disarmed,
}

/// What a host service did.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ServiceResult {
    /// The clipboard holds what the app wrote.
    ClipboardWritten,
    /// What the clipboard holds.
    ClipboardRead(ClipboardContent),
    /// The host asked the platform to play the haptic.
    HapticPlayed,
    /// The service did nothing.
    Failed(ServiceFailure),
}

/// Why a host service did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServiceFailure {
    /// The platform refused.
    Refused,
    /// The platform has no such service.
    Unavailable,
}

/// What the clipboard holds, or what the app puts on it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClipboardContent {
    /// Plain text, which other apps can paste. The app always writes it beside its own data.
    pub plain_text: Option<String>,
    /// The app's own format, which the host does not look inside.
    pub app_data: Option<AppData>,
}

/// Data in a format of the app's own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppData {
    /// The format's name, such as `com.avinoam.notebook-rust.fragment`.
    pub format: String,
    /// The data.
    pub bytes: Vec<u8>,
}
