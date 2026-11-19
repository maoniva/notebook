//! Runs any app that implements the host contract, with one folder per platform.
//!
//! [`desktop`] is the host for Linux and, at first, macOS: one window through winit, whose frames are drawn on the
//! processor with `drawing-cpu` and presented through softbuffer. [`ios`] is the host for iOS: one scene whose
//! scroll view takes the person's gestures and whose frames are drawn on the processor too.

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
/// Where each platform keeps an app's data folder, as pure functions of what the environment holds.
///
/// They are built on every platform, so the rule for Linux, macOS and iOS can each be tested on Linux against
/// made-up paths. The data folder each host offers, such as `desktop::data_folder`, applies the rule for its own
/// platform to this process's environment.
pub mod data_folder;
/// The host for the desktop: Linux and, at first, macOS.
///
/// [`desktop::run`] opens one window and runs an app in it until the app closes it. [`desktop::DrivenWindow`] opens
/// one whose event loop, clock and input a program gives instead, to run a script against it.
/// [`desktop::WindowHost`] keeps the host contract's rules for that window without the window itself, so the rules
/// can be tested with no screen. What differs between Linux and macOS, such as the host abilities and where an app's
/// data folder is, lives in one file for each.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod desktop;
mod fallback_preferences;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "ios"))]
mod frame_log;
/// The host for iOS, written in Rust on `UIKit`.
///
/// [`ios::run`] runs an app in the app's one scene, in a `UIScrollView` that the host owns and whose place it
/// reports to the app. [`ios::ScrollerHost`] keeps the host contract's rules for that scroll view without `UIKit`,
/// so the rules can be tested on any platform.
///
/// The module is built on every platform, not only on iOS, so that its logic is compiled and tested on Linux with
/// the rest of the workspace; only the parts that talk to `UIKit` are built for iOS alone. That is a decision, and
/// its cost is two stand-ins on other platforms: [`ios::run`] returns [`ios::NotIos`] at once, and
/// [`ios::data_folder`] gives `None`.
pub mod ios;
