//! Runs any app that implements the host contract, with one folder per platform.
//!
//! [`desktop`] is the host for Linux: one window through winit, whose frames are drawn on the processor with
//! `drawing-vello` and presented through softbuffer. [`macos`] is the host for macOS, on `AppKit`, and [`ios`] the
//! host for iOS, on `UIKit`: each owns a scroll view of its platform's that takes the person's scrolling. The macOS
//! host draws its frames on the graphics card, onto a Metal layer that presents with the scroll view's commit; the
//! iOS host draws them on the processor. Every host draws through the seam `drawing::FrameRenderer`. [`apple`] holds
//! what the two Apple hosts share.

/// What the macOS and iOS hosts share: the rules for an app in a scroll view the host owns, and how it draws.
///
/// Drawing is on the graphics card onto a Metal layer ([`apple::LayerDrawing`]), or an image drawn on the processor
/// set as a layer's contents, which the iOS host still does. The data folder is here too.
///
/// [`apple::ScrollerHost`] is built on every platform, so that both hosts' rules are tested on Linux; the parts that
/// talk to Apple's libraries are built for macOS and iOS alone.
pub mod apple;
/// Where each platform keeps an app's data folder, as pure functions of what the environment holds.
///
/// They are built on every platform, so the rule for Linux, macOS and iOS can each be tested on Linux against
/// made-up paths. The data folder each host offers, such as `desktop::data_folder`, applies the rule for its own
/// platform to this process's environment.
pub mod data_folder;
/// The host for Linux.
///
/// [`desktop::run`] opens one window and runs an app in it until the app closes it. [`desktop::DrivenWindow`] opens
/// one whose event loop, clock and input a program gives instead, to run a script against it.
/// [`desktop::WindowHost`] keeps the host contract's rules for that window without the window itself, so the rules
/// can be tested with no screen.
#[cfg(target_os = "linux")]
pub mod desktop;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "ios"))]
mod fallback_preferences;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "ios"))]
mod frame_log;
/// The host for iOS, written in Rust on `UIKit`.
///
/// [`ios::run`] runs an app in the app's one scene, in a `UIScrollView` that the host owns and whose place it
/// reports to the app through an [`apple::ScrollerHost`].
///
/// The module is built on every platform, not only on iOS, so that its logic is compiled and tested on Linux with
/// the rest of the workspace; only the parts that talk to `UIKit` are built for iOS alone. That is a decision, and
/// its cost is two stand-ins on other platforms: [`ios::run`] returns [`ios::NotIos`] at once, and
/// [`ios::data_folder`] gives `None`.
pub mod ios;
/// The host for macOS, written in Rust on `AppKit`.
///
/// [`macos::run`] opens one window with no title bar and runs an app in it, in an `NSScrollView` that the host owns
/// and whose place it reports to the app through an [`apple::ScrollerHost`]. What the host can say about `AppKit`
/// without `AppKit`, such as how the scroll view is moving ([`macos::ScrollerMotionTracker`]) and what the title
/// bar covers, is built on every platform and tested on Linux, as the iOS host's is. On other platforms
/// [`macos::run`] returns [`macos::RunError::NotMacos`] at once, and [`macos::data_folder`] gives `None`.
pub mod macos;
mod platform_clipboard;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod platform_input;

pub use platform_clipboard::PlatformClipboard;
mod thread_wakes;
/// The driven window of the desktop program's host on its platform, for running a script against the real program.
///
/// It is [`desktop::DrivenWindow`] on Linux and [`macos::DrivenWindow`] on macOS, with the same calls, beside the
/// host abilities that host reports (`docs/design/driving-a-host.md`).
///
/// A call that the platform's host cannot take, such as a key on macOS or a move of a scroller on Linux, which owns
/// none, is dropped there with a line in the frame log and answered as ignored, as the host itself would answer it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod driven {
    #[cfg(target_os = "linux")]
    pub use crate::desktop::HOST_ABILITIES;
    #[cfg(target_os = "linux")]
    pub use crate::desktop::{
        DesktopError as DrivenWindowError, DrivenWindow, DrivenWindowOptions,
    };
    #[cfg(target_os = "macos")]
    pub use crate::macos::{
        DrivenWindow, DrivenWindowError, DrivenWindowOptions, MACOS_ABILITIES as HOST_ABILITIES,
    };

    /// How far each channel of each pixel of a frame the driven window presents may differ from the processor
    /// renderer's.
    ///
    /// The Linux host draws on the processor.
    #[cfg(target_os = "linux")]
    pub const FRAME_CHANNEL_TOLERANCE: u8 = 0;
    /// How far each channel of each pixel of a frame the driven window presents may differ from the processor
    /// renderer's.
    ///
    /// The macOS host draws on the graphics card, whose anti-aliased edges of rounded rectangles differ by up to 2
    /// (`docs/design/scripts.md`).
    #[cfg(target_os = "macos")]
    pub const FRAME_CHANNEL_TOLERANCE: u8 = 2;
    pub use crate::platform_input::{InputMethodEvent, WheelDelta};
}
/// The one window of a desktop program, on its platform's own host: [`desktop`] on Linux and [`macos`] on macOS.
///
/// A program that runs on both calls [`window::run`] with [`window::WindowOptions`] and finds its data folder with
/// [`window::data_folder`], and never asks which platform it runs on.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod window {
    #[cfg(target_os = "linux")]
    pub use crate::desktop::{WindowOptions, data_folder, run};
    #[cfg(target_os = "macos")]
    pub use crate::macos::{WindowOptions, data_folder, run};
}
