//! Runs any app that implements the host contract, with one folder per platform.
//!
//! [`desktop`] is the host for Linux and, at first, macOS: one window through winit, whose frames are drawn on the
//! processor with `drawing-cpu` and presented through softbuffer. [`ios`] is the host for iOS: one scene whose
//! scroll view takes the person's gestures and whose frames are drawn on the processor too.

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
/// The host for the desktop: Linux and, at first, macOS.
///
/// [`desktop::run`] opens one window and runs an app in it until the app closes it. [`desktop::WindowHost`] keeps the host
/// contract's rules for that window without the window itself, so the rules can be tested with no screen. What
/// differs between Linux and macOS, such as the host abilities and where an app's data folder is, lives in one file
/// for each.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod desktop;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "ios"))]
mod frame_log;
/// The host for iOS, written in Rust on `UIKit`.
///
/// [`ios::run`] runs an app in the app's one scene, in a `UIScrollView` that the host owns and whose place it
/// reports to the app. [`ios::ScrollerHost`] keeps the host contract's rules for that scroll view without `UIKit`,
/// so the rules can be tested on any platform. On a platform other than iOS, [`ios::run`] returns at once.
pub mod ios;
