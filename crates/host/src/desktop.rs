//! The host for the desktop: Linux and, at first, macOS.
//!
//! [`run`] opens one window and runs an app in it until the app closes it. [`WindowHost`] keeps the host
//! contract's rules for that window without the window itself, so the rules can be tested with no screen. What
//! differs between Linux and macOS, such as the host abilities and where an app's data folder is, lives in one file
//! for each.

mod event_loop;
mod frame_log;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod pixels;
mod presenting;
mod window_host;

use std::time::Instant;

use geometry::Size;

pub use event_loop::run;
#[cfg(target_os = "linux")]
pub use linux::data_folder;
#[cfg(target_os = "macos")]
pub use macos::data_folder;
pub use window_host::{SurfaceSize, WheelDelta, WindowHost};

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// How [`run`] opens its window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// The window's title.
    pub title: String,
    /// The size of the window's inside when it opens, in pixels, which the platform may change.
    pub surface_size: Size,
    /// When given, the moment the program started. A line then goes to standard error for that moment, for the
    /// moment [`run`] is called, when the event loop and the window are made and for each frame presented, with
    /// the time since the program started, the wall clock and how long each frame took, for measuring.
    pub frame_log: Option<Instant>,
}

/// Why [`run`] stopped before the app closed the window.
#[derive(Debug)]
pub struct DesktopError {
    message: String,
}

impl DesktopError {
    fn from_platform(error: impl std::fmt::Display) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl std::fmt::Display for DesktopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the window system failed: {}", self.message)
    }
}

impl std::error::Error for DesktopError {}
