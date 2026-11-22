//! The host for Linux: one window through winit, whose frames are drawn on the graphics card with `drawing-vello`,
//! through Vulkan, onto a surface of the window.
//!
//! [`run`] opens one window and runs an app in it until the app closes it. [`DrivenWindow`] opens one whose event
//! loop, clock and input a program gives instead, to run a script against it. [`WindowHost`] keeps the host
//! contract's rules for that window without the window itself, so the rules can be tested with no screen.
//!
//! The crate holds nothing on any other platform.
#![cfg(target_os = "linux")]

mod driven_window;
mod event_loop;
mod linux;
mod window_drawing;
mod window_host;
mod window_placing;
mod winit_input_method;
mod x11_clipboard;

use std::path::PathBuf;
use std::time::Instant;

use geometry::Size;
use host_contract::HostAbilities;

pub use driven_window::{DrivenWindow, DrivenWindowOptions};
pub use event_loop::run;
pub use linux::{cache_folder, data_folder};
pub use window_host::{
    InputMethodEvent, InputMethodRequest, InputMethodState, KeyPress, MOST_SURROUNDING_TEXT_BYTES,
    SurfaceSize, SurroundingText, WheelDelta, WindowHost, surrounding_text,
};
pub use window_placing::WindowReport;

/// The host abilities the Linux host reports.
pub const HOST_ABILITIES: HostAbilities = linux::ABILITIES;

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
    /// The app's own cache folder, where the graphics card's compiled pipelines are kept between launches, so that
    /// a later launch need not compile them again. With none, every launch compiles them, or finds them in the
    /// driver's own cache.
    pub cache_folder: Option<PathBuf>,
}

/// Why [`run`] stopped before the app closed the window.
#[derive(Debug)]
pub struct RunError {
    message: String,
}

impl RunError {
    fn from_platform(error: impl std::fmt::Display) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the window system failed: {}", self.message)
    }
}

impl std::error::Error for RunError {}
