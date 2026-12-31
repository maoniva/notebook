use std::time::Duration;

use geometry::{Insets, Rect, Scale, Size};

use crate::{GestureValues, SheetArea, Sheets, TimeZoneOffsets};

/// Everything the host reports about the room the app has, what the host does itself, and what the person chose.
///
/// The host sends it whole in [`HostEventKind::Started`](crate::HostEventKind::Started), and again whenever any
/// part of it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct HostState {
    /// The room the app has.
    pub area: AppArea,
    /// What the host does itself.
    pub abilities: HostAbilities,
    /// Settings the person chose on the platform.
    pub preferences: Preferences,
    /// The distances and times by which the platform tells gestures apart.
    pub gesture_values: GestureValues,
    /// The inside of the platform sheet, or `None` while none shows.
    pub sheet: Option<SheetArea>,
}

/// The room the app has, in app area coordinates: the origin is its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppArea {
    /// The size given to the app. It may be fractional when the scale is.
    pub size: Size,
    /// The screen's density.
    pub scale: Scale,
    /// How far in from each edge the platform draws over the app area or makes it unsafe to use. The app may draw
    /// there, but nothing a person must reach or read goes there.
    pub covered: Insets,
    /// The part of the app area an on-screen keyboard covers, or `None` when no on-screen keyboard shows or the one
    /// that shows belongs to the platform sheet, which is told in [`SheetArea::covered`](crate::SheetArea::covered).
    pub keyboard: Option<Rect>,
    /// Where the platform draws the window's own buttons over the app area, such as the three at the top left of a
    /// macOS window, or `None` where it draws none there. The app keeps its own controls clear of it.
    pub window_buttons: Option<Rect>,
}

/// What the host does itself, which shared code asks about instead of asking which platform it runs on, and the name of
/// that platform, for the one reader that needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HostAbilities {
    /// The pointer the interface is sized for.
    pub primary_pointer: PointerKind,
    /// The host draws the caret, so the display list leaves it out and the app runs no blink.
    pub draws_caret: bool,
    /// The host draws the selection highlight and its handles, and the caret when it draws that, in views of its own
    /// laid over the frame, so the display list leaves them out and holds a slot for them
    /// ([`PlatformView::SelectionViews`](crate::PlatformView::SelectionViews)), after which is drawn what
    /// goes over them.
    pub draws_selection: bool,
    /// The platform runs the selection gestures, and moves the selection through the text input document.
    pub handles_selection_gestures: bool,
    /// Who supplies momentum, and who owns the scroller.
    pub scrolling: Scrolling,
    /// Which keys move and select by word and by line, and which modifier makes a shortcut.
    pub key_conventions: KeyConventions,
    /// Whether the host plays haptics, so the app asks it for one as a gesture arms and disarms.
    pub haptics: Haptics,
    /// Who shows the app's menus.
    pub menus: Menus,
    /// Who opens the menu of a list's row a finger is held on.
    pub held_rows: HeldRows,
    /// Who shows the app's dialogs.
    pub alerts: Alerts,
    /// Who shows what a person picks a day in.
    pub day_pickers: DayPickers,
    /// Whether the host shows the platform's edit menu when the app asks, and under what name the app offers it.
    pub edit_menu: EditMenu,
    /// Whether a paste from the toolbar is the platform's own paste control, laid over the toolbar's Paste control.
    pub paste_control: PasteControl,
    /// Whether the host can lay segmented controls of the platform's own, in place of those the app draws.
    pub segmented_controls: SegmentedControls,
    /// What the platform shows in the band it covers at the top of the app area.
    pub covered_top: CoveredTop,
    /// Whether the host keeps secrets in a key store, and whether a shared one reaches the person's other devices.
    pub secrets: Secrets,
    /// Whether the host can widen its window when the app asks, with
    /// [`HostRequest::GrowWindow`](crate::HostRequest::GrowWindow), and on which side.
    pub window_growth: WindowGrowth,
    /// Whether the platform has a checker that finds misspelled words, and what else the app may ask of it.
    pub spell_checker: SpellChecker,
    /// Whether the host shows a sheet of the platform's that holds views of the app's own.
    pub sheets: Sheets,
    /// Whether the host shows what the platform knows of a text, such as its definition.
    pub text_look_up: TextLookUp,
    /// The name of the platform that a setting's value travels under when it goes only to the devices of one platform,
    /// such as `macos`: at most 16 characters of `a-z0-9`, never empty, and the same on every device of the platform.
    /// Shared code stores it and compares it with stored names, and never with a name of its own.
    pub settings_platform: &'static str,
    /// The platform the host runs the app on. Only the interface kit's one function that picks between the platform's
    /// version of a component and the kit's own reads it. Everything else asks what the host does itself.
    pub host_platform: HostPlatform,
}

/// What the host's checker of spelling does for the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpellChecker {
    /// There is no checker, and the app asks nothing: the host answers
    /// [`ServiceRequest::FindMisspelledWords`](crate::ServiceRequest::FindMisspelledWords) with
    /// [`ServiceFailure::Unavailable`](crate::ServiceFailure::Unavailable).
    None,
    /// It finds misspelled words and suggests spellings. The platform itself replaces typed text, by its keyboard, and
    /// the app may ask for the capital at a sentence's start where the keyboard made none.
    FindsAndSuggests,
    /// It finds misspelled words, suggests spellings, learns words, and says what the platform puts in place
    /// of text just typed. The platform does none of it in the app's text by itself.
    FindsAndReplaces,
}

/// Whether a host keeps secrets, which it is asked for through
/// [`ServiceRequest::ReadSecrets`](crate::ServiceRequest::ReadSecrets) and the requests beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Secrets {
    /// The host keeps them, and a store marked shared reaches the person's other devices, as iCloud Keychain does.
    Shared,
    /// The host keeps them on this device alone, whether or not a store is marked shared.
    DeviceOnly,
    /// The host keeps none, and answers every request about them
    /// [`ServiceFailure::Unavailable`](crate::ServiceFailure::Unavailable).
    Unavailable,
}

/// Whether a host can widen its window when the app asks, and on which side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowGrowth {
    /// It can move either side edge of the window outwards and keep the other where it is on the screen.
    EitherSide,
    /// It can move only the right edge outwards, since the platform does not let a program move its window.
    RightSide,
    /// It cannot: there is no window, or it is maximised, tiled or full screen.
    Never,
}

/// What the platform shows in the band it covers at the top of the app area, `AppArea::covered`'s top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoveredTop {
    /// A background of its own behind anything it shows there, or no band at all: the app draws as anywhere else.
    Backed,
    /// Only its own text over what the app draws, as a phone's status bar does: the app fades the notes out into the
    /// paper there, so that both stay readable.
    TextOnly,
}

/// Who draws a Paste control, the toolbar's or one beside a field in the platform sheet, and takes the press on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PasteControl {
    /// The app draws it, and a press on it reads the clipboard through the app.
    Drawn,
    /// The host lays the platform's own paste control where the frame's slot for it
    /// ([`PlatformView::PasteControl`](crate::PlatformView::PasteControl)) says,
    /// and sends a press on it as
    /// [`HostEventKind::PlatformPasteControlPressed`](crate::HostEventKind::PlatformPasteControlPressed), since the
    /// platform asks the person before an app reads the clipboard for a paste of its own.
    Platform,
}

impl PasteControl {
    /// Whether the host lays the platform's own.
    #[must_use]
    pub const fn is_the_platforms(self) -> bool {
        matches!(self, Self::Platform)
    }
}

/// Whether a host has a segmented control of the platform's own, which chooses one of a few values side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SegmentedControls {
    /// It has none, and the app draws every one.
    Drawn,
    /// The host says how large the platform's own is, asked with
    /// [`ServiceRequest::MeasureSegmentedControl`](crate::ServiceRequest::MeasureSegmentedControl), lays one where each
    /// slot for it ([`PlatformView::SegmentedControl`](crate::PlatformView::SegmentedControl)) says, showing what the
    /// slot says is chosen, and sends a choice made in it as
    /// [`HostEventKind::PlatformSegmentChosen`](crate::HostEventKind::PlatformSegmentChosen). The app may still draw one
    /// where it wants its own.
    Platform,
}

impl SegmentedControls {
    /// Whether the host lays segmented controls of the platform's own.
    #[must_use]
    pub const fn are_the_platforms(self) -> bool {
        matches!(self, Self::Platform)
    }
}

/// Who shows the app's menus: those a control opens and context menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Menus {
    /// The app draws them.
    Drawn,
    /// The host shows them as the platform's own, each asked for with
    /// [`ServiceRequest::ShowMenu`](crate::ServiceRequest::ShowMenu), but for those the app would rather draw itself.
    Platform,
    /// As [`Self::Platform`], and a menu may hold rows of buttons
    /// ([`PlatformMenuEntry::ButtonRow`](crate::PlatformMenuEntry::ButtonRow)).
    PlatformWithButtonRows,
}

impl Menus {
    /// Whether the host shows them as the platform's own, with rows of buttons or without.
    #[must_use]
    pub const fn are_the_platforms(self) -> bool {
        match self {
            Self::Drawn => false,
            Self::Platform | Self::PlatformWithButtonRows => true,
        }
    }

    /// Whether a menu may hold rows of buttons.
    #[must_use]
    pub const fn have_button_rows(self) -> bool {
        match self {
            Self::Drawn | Self::Platform => false,
            Self::PlatformWithButtonRows => true,
        }
    }
}

/// Who tells that a finger was held on a list's row long enough to open the row's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldRows {
    /// The app does, and opens the menu as any other context menu.
    TimedByApp,
    /// The platform does, by a gesture of its own, and lifts the row from its list beside the menu: a host asks for the
    /// row with [`App::held_row`](crate::App::held_row) and sends
    /// [`HostEventKind::HeldRowLifted`](crate::HostEventKind::HeldRowLifted). Only a host that shows the menus does.
    LiftedByPlatform,
}

/// Who shows the app's dialogs, which ask one thing and wait for the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alerts {
    /// The app draws them.
    Drawn,
    /// The host shows them as the platform's own alerts, each asked for with
    /// [`ServiceRequest::ShowAlert`](crate::ServiceRequest::ShowAlert). A dialog with no `Cancel` button is
    /// never asked for, nor is one the app wants as its own there: the app draws it.
    Platform,
}

/// The platform a host runs the app on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostPlatform {
    /// An iPhone or an iPad.
    Ios,
    /// A Mac.
    Macos,
    /// A Linux desktop.
    Linux,
}

/// Who shows what a person picks a day in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DayPickers {
    /// The app draws a calendar beside the control that opens it.
    Drawn,
    /// The host shows the platform's own over everything, each asked for with
    /// [`ServiceRequest::ShowDayPicker`](crate::ServiceRequest::ShowDayPicker).
    Platform,
}

/// Whether a host shows the platform's edit menu, the menu of editing commands beside a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditMenu {
    /// The host has no edit menu of the platform's to show.
    None,
    /// The host shows the platform's edit menu only when the app sends
    /// [`HostRequest::ShowEditMenu`](crate::HostRequest::ShowEditMenu), never by itself, and the app offers it under
    /// this name, such as "Open iOS Menu". Beside a field in the platform sheet, where the app has no toolbar, the host
    /// shows it by itself.
    OnRequest(&'static str),
}

/// Whether a host shows what the platform knows of a text the app gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextLookUp {
    /// It cannot, and the app offers nothing of it.
    None,
    /// The platform's panel shows it at the text, when the app sends
    /// [`HostRequest::LookUp`](crate::HostRequest::LookUp).
    Panel,
}

/// Whether a host plays haptics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Haptics {
    /// The host plays the haptics the app asks for.
    Played,
    /// The host plays none, and the app asks for none.
    NotPlayed,
}

/// A kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerKind {
    /// A mouse or a trackpad.
    Mouse,
    /// A finger on a touch screen.
    Finger,
    /// A pen.
    Pen,
}

/// Who supplies scrolling momentum, and who owns the scroller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scrolling {
    /// The host sends scroll events with no momentum, and the app makes the momentum itself.
    AppMomentum,
    /// The host owns a platform scroller, reports where it is, and sends no scroll events.
    HostScroller,
}

/// Which keys move and select by word and by line, and which modifier makes a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyConventions {
    /// ⌘ makes shortcuts and goes to line ends, and ⌥ moves by word, as on Apple platforms.
    CommandKey,
    /// Ctrl makes shortcuts and moves by word, and Home and End go to line ends.
    ControlKey,
}

/// Settings the person chose on the platform.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Preferences {
    /// Light or dark.
    pub appearance: Appearance,
    /// The longest gap between two clicks or taps that count as one double click.
    pub double_click_interval: Duration,
    /// How long the caret stays on, and then off, or `None` when it does not blink.
    pub caret_blink_interval: Option<Duration>,
    /// The person asked for less animation.
    pub reduce_motion: bool,
    /// The size, in points, the platform sets body text at, which the app opens at when the library holds no text
    /// size of the person's: 17 on iOS and 13 on the desktop.
    pub body_text_size: u16,
    /// Where the person is, which turns a time into their local day and hour.
    pub time_zone: TimeZoneOffsets,
    /// The platform's switch for correcting misspelled words as they are typed is on. False on a host that does not
    /// answer for typed text ([`SpellChecker::FindsAndReplaces`]).
    pub replaces_misspelled_words: bool,
    /// The platform's switch for a capital at the start of a sentence is on. True where the platform has such a switch
    /// and the host can read nothing of it, as an iPhone may refuse, and false on a host with no checker
    /// ([`SpellChecker::None`]).
    pub capitalizes_sentences: bool,
}

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Appearance {
    /// Dark text on a light background.
    Light,
    /// Light text on a dark background.
    Dark,
}
