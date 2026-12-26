//! The host for Linux: one window through winit, whose frames are drawn with Skia on the graphics card by
//! `drawing-skia`, through Vulkan, onto a swapchain of the window's, or on the software driver with the same code.
//!
//! [`run`] opens one window and runs an app in it until the app closes it. [`WindowHost`] keeps the host contract's
//! rules for that window without the window itself, so the rules can be tested with no screen. [`parts`] holds what
//! the window is made of, from which `host-driving` builds a window that a program drives.
//!
//! With part timing's switch on, as in the speed measurement's build or through the crate's feature `part-timing` for
//! its tests, the host times its own work around the app as parts of their own (rule 29): `take_app_requests` after
//! each event it passes the app and each frame and after text it writes through the text input document,
//! `type_over_selection` when it types a key's text over the selection, `pass_thread_wakes`' check for a wake from a
//! thread, and `after_events` after each window event.
//!
//! With the feature `layer-switches`, which only the build that measures frame layers turns on (rule 31),
//! `run_measuring_layers` runs an app with the renderer drawing layer groups as it is told.
//!
//! The crate holds nothing on any other platform.
#![cfg(target_os = "linux")]

mod event_loop;
mod file_key_store;
mod key_store_check;
mod linux;
mod time_zone_files;
mod timed_parts;
mod window_drawing;
mod window_host;
mod window_parts;
mod window_placing;
mod winit_input_method;
mod x11_clipboard;

use std::path::PathBuf;
use std::time::Instant;

use geometry::Size;
use host_contract::HostAbilities;
pub use host_shared::{FirstUse, FirstUseArrangement};

pub use event_loop::run;
#[cfg(feature = "layer-switches")]
pub use event_loop::run_measuring_layers;
pub use file_key_store::FileKeyStore;
pub use key_store_check::check_key_store;
pub use linux::{cache_folder, data_folder, emoji_font, system_font_files};
pub use time_zone_files::TimeZoneFiles;
pub use window_host::{
    InputMethodEvent, InputMethodRequest, InputMethodState, KeyPress, MOST_SURROUNDING_TEXT_BYTES,
    SurfaceSize, SurroundingText, WheelDelta, WindowChange, WindowHost, surrounding_text,
};
pub use window_placing::WindowReport;

#[cfg(feature = "layer-switches")]
pub use window_drawing::FrameLayerDrawing;

/// What the host's window is made of, for a window that a program drives, which `host-driving` builds from these
/// parts as [`run`] does.
pub mod parts {
    pub use crate::window_drawing::{WindowDrawing, WindowDrawingPreparation};
    pub use crate::window_host::winit_sends;
    pub use crate::window_parts::{
        change_window, cursor_icon, log_frame_sizes, surface_size, window_attributes,
    };
    pub use crate::winit_input_method::tell_input_method;
}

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
    /// The app's own cache folder, where the graphics card's compiled pipelines are kept between launches when
    /// `first_use` says to.
    pub cache_folder: Option<PathBuf>,
    /// What the host does so that the frames of a first use draw without a stutter.
    pub first_use: FirstUse,
    /// The app's own data folder, where the host's key store keeps each secret in a file only the user can read
    /// ([`FileKeyStore`]). With none, the key store's requests are answered unavailable.
    pub data_folder: Option<PathBuf>,
    /// When given, a file each frame presented is also written to as a PNG, drawn on the processor with the renderer
    /// that draws stored images, in place of the frame before: for a check of the real program, which stores it as
    /// the stored image the screen is compared with.
    pub processor_frame_file: Option<PathBuf>,
}

/// Why [`run`] stopped before the app closed the window.
#[derive(Debug)]
pub struct RunError {
    message: String,
}

impl RunError {
    /// The error for what the window system said went wrong.
    pub fn from_platform(error: impl std::fmt::Display) -> Self {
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
