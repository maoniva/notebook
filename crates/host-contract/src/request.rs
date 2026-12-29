use std::ops::Range;
use std::time::Duration;

use geometry::Size;

use crate::{
    AlertAnswer, AlertFieldCheck, Appearance, HostTime, MenuBar, PlatformAlert, PlatformMenu,
    Scroller, ScrollerName, TextToLookUp,
};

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
    /// A scroller of the host's, described whole: made with the first that names it, and changed where it differs
    /// after that. Sent only to a host whose [`HostAbilities::scrolling`](crate::HostAbilities) is
    /// [`Scrolling::HostScroller`](crate::Scrolling::HostScroller).
    SetScroller(Scroller),
    /// The scroller of this name goes, until a `SetScroller` names it again.
    RemoveScroller(ScrollerName),
    /// Show the platform's edit menu at the selection, without cut, copy, paste and select all, which the toolbar
    /// holds. Sent only to a host whose [`HostAbilities::edit_menu`](crate::HostAbilities) is
    /// [`EditMenu::OnRequest`](crate::EditMenu::OnRequest).
    ShowEditMenu,
    /// Show the platform's panel of what it knows of this text, such as its definition. Sent only to a host whose
    /// [`HostAbilities::text_look_up`](crate::HostAbilities) is [`TextLookUp::Panel`](crate::TextLookUp::Panel).
    LookUp(TextToLookUp),
    /// A host service, which the host answers later with exactly one
    /// [`HostEventKind::ServiceReply`](crate::HostEventKind::ServiceReply).
    Service {
        /// The app's id for the request, never used again.
        id: RequestId,
        /// What the app asks for.
        service: ServiceRequest,
    },
    /// Show a platform sheet for views of the app's own, this many pixels tall inside, or give the one that shows that
    /// height. The room it has arrives as [`HostState::sheet`](crate::HostState) in a `StateChanged`, and may be more
    /// than asked. Sent only to a host whose [`HostAbilities::sheets`](crate::HostAbilities) is
    /// [`Sheets::Shown`](crate::Sheets::Shown).
    ShowSheet {
        /// The height, without what the platform adds.
        height: f32,
    },
    /// Close the platform sheet that shows.
    CloseSheet,
    /// Close the window, after [`Lifecycle::CloseRequested`](crate::Lifecycle::CloseRequested).
    Close,
    /// The least size of the window's inside, in pixels as [`AppArea::size`](crate::AppArea) counts, in place of the
    /// one before. A window under it is enlarged at once, keeping its top left corner; a lower one never shrinks it.
    SetMinimumWindowSize(Size),
    /// Widen the window's inside by `left` on its left side and `right` on its right, keeping the rest of it where
    /// it is on the screen. Sent only for a side [`HostAbilities::window_growth`](crate::HostAbilities) allows. The
    /// room arrives as a `StateChanged`, as for any resize, and may be less than asked.
    GrowWindow {
        /// How far to move the left edge outwards, in pixels.
        left: f32,
        /// How far to move the right edge outwards, in pixels.
        right: f32,
        /// How the app would like the growth made.
        motion: WindowGrowthMotion,
    },
    /// How opaque the window's own buttons are drawn from now on, from 0 to 1, where the platform draws them. They are
    /// at 1 until the first, and the host may draw them at 1 whatever was asked, as for a person who uses a screen
    /// reader. A host whose window has no buttons over the app area ignores it.
    SetWindowButtonsOpacity(f32),
    /// How opaque the window's bright edge is drawn from now on, by the rules of
    /// [`SetWindowButtonsOpacity`](Self::SetWindowButtonsOpacity). A host whose window has no such edge ignores it.
    SetWindowEdgeOpacity(f32),
    /// What the platform draws itself over and around the app area is drawn in this appearance from now on: the title
    /// bar, the scroll bars, the edit menu and the on-screen keyboard. The app sends it as it starts and whenever the
    /// person's choice changes. The host goes on reporting the platform's own in
    /// [`Preferences::appearance`](crate::Preferences::appearance).
    SetAppearance(AppearanceAsked),
    /// The menus the app puts in the platform's menu bar, after the platform's own, in place of the ones before. A
    /// host with no menu bar ignores it. Choosing an item sends
    /// [`HostEventKind::MenuBarItemChosen`](crate::HostEventKind::MenuBarItemChosen) with its action.
    SetMenuBar(MenuBar),
    /// Close the menu this [`ServiceRequest::ShowMenu`] asked for, or never open it when it waits still. The request is
    /// answered as for any menu closed with nothing chosen. A menu that closed already is left alone.
    CloseMenu(RequestId),
    /// Close the alert this [`ServiceRequest::ShowAlert`] asked for, by the rules of [`CloseMenu`](Self::CloseMenu).
    CloseAlert(RequestId),
    /// What the app says of the text in this alert's field, in answer to each
    /// [`HostEventKind::AlertTextChanged`](crate::HostEventKind::AlertTextChanged).
    AlertFieldChecked(RequestId, AlertFieldCheck),
}

/// The appearance the app asks the host to draw what the platform draws in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppearanceAsked {
    /// The platform's own, whichever it is, which the window goes on following where the platform tells of its changes.
    #[default]
    PlatformsOwn,
    /// This one, whatever the platform's own is or becomes.
    Always(Appearance),
}

impl AppearanceAsked {
    /// The appearance to draw in while the platform's own is `platform`.
    #[must_use]
    pub const fn on_platform(self, platform: Appearance) -> Appearance {
        match self {
            Self::PlatformsOwn => platform,
            Self::Always(appearance) => appearance,
        }
    }
}

/// How the app would like a window's growth made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowGrowthMotion {
    /// In one step.
    AtOnce,
    /// Along a spring: the time one undamped swing takes, and the share of the damping that would just stop an
    /// overshoot.
    Spring {
        /// The time one undamped swing takes.
        response: Duration,
        /// The share of critical damping.
        damping: f32,
    },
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
    /// Arrows left and right, over an edge that drags sideways.
    ResizeSideways,
}

/// A change to text input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextInputRequest {
    /// Text input is wanted. Sent again while started, it changes the kind of text or the scroller.
    Start {
        /// The kind of text.
        content_type: InputContentType,
        /// The scroller the text scrolls with, so that a host whose platform draws the caret keeps it moving with
        /// the text, or `None` for text that does not scroll.
        scroller: Option<ScrollerName>,
    },
    /// Nothing takes text any more.
    Stop,
    /// The app changed the text, the selection or where they sit on screen, other than through the document.
    Changed(InputChanges),
    /// The app needs the composition to end, keeping its text.
    EndComposing,
    /// The person is to type now, as in a note just made, one whose paper they tapped above or below, or a field they
    /// tapped after the platform put the keyboard away: a host whose platform raises an on-screen keyboard only when
    /// the person taps the text raises it, as that tap would. Sent only while text input is started.
    RaiseKeyboard,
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
#[derive(Clone, Debug, PartialEq)]
pub enum ServiceRequest {
    /// Put every representation of this on the clipboard. Answered with [`ServiceResult::ClipboardWritten`].
    WriteClipboard(ClipboardContent),
    /// Read the clipboard. Answered with [`ServiceResult::ClipboardRead`].
    ReadClipboard {
        /// The formats the app can use, most wanted first. The reply holds those the clipboard has, in this order,
        /// and no others.
        formats: Vec<String>,
    },
    /// Play a haptic now. Asked only of a host whose [`HostAbilities::haptics`](crate::HostAbilities) is
    /// [`Haptics::Played`](crate::Haptics::Played). Answered with [`ServiceResult::HapticPlayed`].
    PlayHaptic(Haptic),
    /// Say whether the clipboard holds any of these formats, without reading it, so the platform does not ask the
    /// person to allow a paste. Answered with [`ServiceResult::ClipboardChecked`].
    CheckClipboard {
        /// The formats the app can paste.
        formats: Vec<String>,
    },
    /// Read every secret the host's key store holds in `store`. Answered with [`ServiceResult::SecretsRead`].
    ReadSecrets {
        /// Which items.
        store: SecretStore,
    },
    /// Keep `bytes` as the secret `account` of `store`, unless the store holds that account already, which is never
    /// overwritten. Answered with [`ServiceResult::SecretWritten`] or [`ServiceResult::SecretAlreadyThere`].
    WriteSecret {
        /// Which items.
        store: SecretStore,
        /// The secret's name within the store, such as a library id.
        account: String,
        /// The secret.
        bytes: SecretBytes,
    },
    /// Remove the secret `account` of `store`, from every device it reached when the store is shared. Answered with
    /// [`ServiceResult::SecretDeleted`], whether or not the store held it.
    DeleteSecret {
        /// Which items.
        store: SecretStore,
        /// The secret's name within the store.
        account: String,
    },
    /// Find the misspelled words of a text, in the language the platform's checker takes the text to be in. Asked only
    /// of a host whose [`HostAbilities::spell_checker`](crate::HostAbilities) is not
    /// [`SpellChecker::None`](crate::SpellChecker::None). Answered with [`ServiceResult::MisspelledWordsFound`].
    FindMisspelledWords {
        /// The whole text of one block, which a checker needs to tell the language.
        text: String,
    },
    /// Suggest spellings for one misspelled word of a text. Asked only of a host whose
    /// [`HostAbilities::spell_checker`](crate::HostAbilities) is not
    /// [`SpellChecker::None`](crate::SpellChecker::None). Answered with [`ServiceResult::SpellingsSuggested`].
    SuggestSpellings {
        /// The whole text of the word's block.
        text: String,
        /// The word, as UTF-8 byte offsets into the text on character boundaries.
        word: Range<usize>,
    },
    /// Say what the platform puts in place of text just typed: corrected words and capitals, as the request says, and
    /// text replacements, smart quotes and dashes and a full stop for two spaces, by the platform's own switches. A
    /// host whose checker only [finds and suggests](crate::SpellChecker::FindsAndSuggests) leaves all but the capital
    /// at a sentence's start to its keyboard. Answered with [`ServiceResult::TypedReplaced`].
    ReplaceTyped {
        /// The whole text of the block typed in, which tells the language, where words start and which way a quote
        /// opens.
        text: String,
        /// The text just typed that may be replaced, as UTF-8 byte offsets into the text on character boundaries. No
        /// other text is.
        replaceable: Range<usize>,
        /// Which misspelled words may be corrected. The platform's own switch for that is
        /// [`Preferences::replaces_misspelled_words`](crate::Preferences), and the host does not look at it here.
        corrected_words: CorrectedWords,
        /// Whether capitals may be put in. The platform's own switch for that is
        /// [`Preferences::capitalizes_sentences`](crate::Preferences), and the host does not look at it here.
        with_capitals: bool,
    },
    /// Put a word in the person's own dictionary, so that no app finds it misspelled again. Asked only of a host whose
    /// [`HostAbilities::spell_checker`](crate::HostAbilities) is
    /// [`SpellChecker::FindsAndReplaces`](crate::SpellChecker::FindsAndReplaces). Answered with
    /// [`ServiceResult::SpellingLearned`].
    LearnSpelling {
        /// The word, as it is written.
        word: String,
    },
    /// Show a menu of the platform's, once the call that made this request has returned. Asked only of a host whose
    /// [`HostAbilities::menus`](crate::HostAbilities) says the menus are the platform's ([`Menus`](crate::Menus)). Answered with
    /// [`ServiceResult::MenuClosed`] when the menu closes, and events go on reaching the app until then.
    ShowMenu(PlatformMenu),
    /// Show an alert of the platform's, once the call that made this request has returned. Asked only of a host whose
    /// [`HostAbilities::alerts`](crate::HostAbilities) is [`Alerts::Platform`](crate::Alerts::Platform). Answered with
    /// [`ServiceResult::AlertAnswered`] when the alert closes. It is boxed, since a request is as large as its largest
    /// kind and an alert is twice the size of any other.
    ShowAlert(Box<PlatformAlert>),
}

/// Which misspelled words of text just typed the platform may correct. Every other kind of replacement comes all the
/// same.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CorrectedWords {
    /// No word.
    NoWord,
    /// Every word but these, each as it is written: another capital is another word.
    AllBut(Vec<String>),
}

impl CorrectedWords {
    /// Every word.
    #[must_use]
    pub const fn all() -> Self {
        Self::AllBut(Vec::new())
    }

    /// Whether `word`, the whole of the text a corrected word would replace, may be corrected.
    #[must_use]
    pub fn allows(&self, word: &str) -> bool {
        match self {
            Self::NoWord => false,
            Self::AllBut(left_as_written) => !left_as_written.iter().any(|kept| kept == word),
        }
    }
}

/// What the platform puts in place of a stretch of text just typed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PlatformReplacement {
    /// The text replaced, as UTF-8 byte offsets on character boundaries into the text asked about. It is never empty.
    pub range: Range<usize>,
    /// The text put in its place, with no line break.
    pub text: String,
}

/// The items of the host's key store a request names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SecretStore {
    /// The app's name for the items, such as `com.example.app.library-key`. On a host that keeps secrets in
    /// files, its last part after a `.` names the folder they are kept in.
    pub service: String,
    /// The items reach the person's other devices, where the host's [`Secrets`](crate::Secrets) is
    /// [`Shared`](crate::Secrets::Shared), as library keys do; or they stay on this device, as the device key does.
    pub shared: bool,
}

/// One secret of the host's key store.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Secret {
    /// Its name within the store.
    pub account: String,
    /// The secret.
    pub bytes: SecretBytes,
}

/// The bytes of a secret, which show only their count when printed, so that no log holds a secret.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct SecretBytes(pub Vec<u8>);

impl std::fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SecretBytes({} bytes)", self.0.len())
    }
}

/// A haptic, named for what the person's gesture did, so each host plays the feel its platform gives that moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Haptic {
    /// A gesture went past the distance from which letting go acts.
    Armed,
    /// The gesture came back inside that distance, so letting go will do nothing.
    Disarmed,
    /// A drag picked something up, such as a list item by its list marker.
    Lifted,
    /// Where the dragged thing would land changed by one step: another place among the others, or another depth.
    PlaceChanged,
    /// A dragged value landed on a place that holds it lightly, such as a slider's default.
    Caught,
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
    /// Whether the clipboard holds any of the formats asked about.
    ClipboardChecked(bool),
    /// Every secret of the store asked about, in no particular order.
    SecretsRead(Vec<Secret>),
    /// The store keeps the secret written.
    SecretWritten,
    /// The store held the account already, with these bytes, and kept them.
    SecretAlreadyThere(SecretBytes),
    /// The store holds no secret of that account.
    SecretDeleted,
    /// The misspelled words of the text asked about, as UTF-8 byte offsets into it: each on character boundaries, in
    /// order and not overlapping.
    MisspelledWordsFound(Vec<Range<usize>>),
    /// The spellings suggested for the word asked about, the best first, or none.
    SpellingsSuggested(Vec<String>),
    /// What the platform puts in place of the text just typed, each wholly in the stretch that may be replaced, in
    /// order and not overlapping: one for each word, quote, dash and pair of spaces, never two as one.
    TypedReplaced(Vec<PlatformReplacement>),
    /// The word goes into the person's dictionary. Every request to find misspelled words made after the one to learn it
    /// knows of it, though the dictionary may not hold it yet as this reply comes.
    SpellingLearned,
    /// The menu closed.
    MenuClosed {
        /// The place of the item chosen among [`PlatformMenu::items`], from 0, or `None` when none was.
        chosen: Option<usize>,
    },
    /// The alert closed.
    AlertAnswered(AlertAnswer),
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

/// The name of plain text in UTF-8 among a clipboard's representations, which every host turns into its platform's
/// plain text.
pub const PLAIN_TEXT_FORMAT: &str = "text/plain;charset=utf-8";

/// What the clipboard holds, or what the app puts on it: the same content in one or more named formats.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClipboardContent {
    /// Each format the content is in, once each.
    pub representations: Vec<ClipboardRepresentation>,
}

impl ClipboardContent {
    /// The bytes of the representation named `format`, if the content is in that format.
    #[must_use]
    pub fn representation(&self, format: &str) -> Option<&[u8]> {
        self.representations
            .iter()
            .find(|representation| representation.format == format)
            .map(|representation| representation.bytes.as_slice())
    }

    /// The plain text representation, if there is one and it is UTF-8.
    #[must_use]
    pub fn plain_text(&self) -> Option<&str> {
        self.representation(PLAIN_TEXT_FORMAT)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
    }
}

/// The content of a clipboard in one format.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClipboardRepresentation {
    /// The format's name: [`PLAIN_TEXT_FORMAT`], another MIME type, or an app's own name such as
    /// `com.example.app.fragment`.
    pub format: String,
    /// The content in that format.
    pub bytes: Vec<u8>,
}

impl ClipboardRepresentation {
    /// Plain text, as [`PLAIN_TEXT_FORMAT`].
    #[must_use]
    pub fn plain_text(text: &str) -> Self {
        Self {
            format: PLAIN_TEXT_FORMAT.to_owned(),
            bytes: text.as_bytes().to_vec(),
        }
    }
}
