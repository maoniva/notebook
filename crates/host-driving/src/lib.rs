//! Driving a real host's window from a program, for the script driver: the driven windows of the Linux and macOS
//! hosts, and on macOS recording, playing and comparing traces of scrolling, with the platform's own `NSTextView`
//! to compare the app with.
//!
//! It is a test-only crate: the programs that ship never depend on it, so none of this is in them (ADR 0016).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
/// Traces of scrolling on macOS: what one holds, comparing the app's with the platform's own, and recording one.
///
/// What a trace holds and how two compare is built on every platform and tested on Linux; recording one is built
/// for macOS alone, and on every other platform answers that it does not run there.
pub mod scroll_trace;

/// The driven window of the desktop program's host on its platform, for running a script against the real program.
///
/// It is the Linux host's driven window on Linux and the macOS host's on macOS, with the same calls, beside the host
/// abilities that host reports (`docs/design/driving-a-host.md`).
///
/// A call that the platform's host cannot take, such as a key on macOS or a move of a scroller on Linux, which owns
/// none, is dropped there with a line in the frame log and answered as ignored, as the host itself would answer it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod driven {
    #[cfg(target_os = "macos")]
    pub use crate::macos::{DrivenWindow, DrivenWindowError, DrivenWindowOptions};
    /// What the macOS host does itself in a window a script drives: all but the menus, the alerts and Look Up's panel.
    ///
    /// The kit draws the menus and the alerts there, since the loop of an open `NSMenu` would hold the driver, which
    /// answers no `NSAlert` either.
    #[cfg(target_os = "macos")]
    pub const HOST_ABILITIES: host_contract::HostAbilities = host_contract::HostAbilities {
        menus: host_contract::Menus::Drawn,
        held_rows: host_contract::HeldRows::TimedByApp,
        alerts: host_contract::Alerts::Drawn,
        day_pickers: host_contract::DayPickers::Drawn,
        text_look_up: host_contract::TextLookUp::None,
        ..host_macos::MACOS_ABILITIES
    };

    #[cfg(target_os = "linux")]
    pub use crate::linux::{DrivenWindow, DrivenWindowOptions};
    pub use drawing_skia::Image as PresentedImage;
    #[cfg(target_os = "linux")]
    pub use host_linux::HOST_ABILITIES;
    #[cfg(target_os = "linux")]
    pub use host_linux::RunError as DrivenWindowError;
    pub use host_shared::{InputMethodEvent, WheelDelta};

    /// Whether the driven window's frames are compared with stored images, which hold `FreeType`'s glyphs: not on
    /// macOS, where Core Text draws the glyphs (`docs/design/scripts.md`, "Stored images").
    pub const STORED_IMAGES_COMPARED: bool = cfg!(not(target_os = "macos"));
}
