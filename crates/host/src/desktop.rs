mod driven_window;
mod event_loop;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod pixels;
mod presenting;
mod window_host;

use std::time::Instant;

use geometry::Size;
use host_contract::HostAbilities;

#[cfg(target_os = "macos")]
pub use crate::apple::data_folder;
pub use driven_window::{DrivenWindow, DrivenWindowOptions};
pub use event_loop::run;
#[cfg(target_os = "linux")]
pub use linux::data_folder;
pub use window_host::{SurfaceSize, WheelDelta, WindowHost};

/// The host abilities the desktop host reports on this platform.
pub const HOST_ABILITIES: HostAbilities = platform::ABILITIES;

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
