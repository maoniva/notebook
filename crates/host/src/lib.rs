//! Runs any app that implements the host contract, with one folder per platform.
//!
//! [`desktop`] is the host for Linux: one window through winit, whose frames are drawn on the processor with
//! `drawing-cpu` and presented through softbuffer. [`macos`] is the host for macOS, on `AppKit`, and [`ios`] the
//! host for iOS, on `UIKit`: each owns a scroll view of its platform's that takes the person's scrolling, and draws its
//! frames on the processor too. [`apple`] holds what the two Apple hosts share.

/// What the macOS and iOS hosts share: the contract's rules for an app in a scroll view the host owns, presenting
/// an image drawn on the processor, and the data folder.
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
/// [`macos::run`] returns [`macos::NotMacos`] at once, and [`macos::data_folder`] gives `None`.
pub mod macos;
mod thread_wakes;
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
