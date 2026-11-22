//! The one window of a desktop program, on its platform's own host: `host-linux` on Linux and `host-macos` on macOS.
//!
//! A program that runs on both platforms takes its window from [`window`] and never asks which platform it runs on.
//! Each host is a crate of its own: `host-linux`, `host-macos` and `host-ios`, with `host-apple` for what the two
//! Apple hosts share and `host-shared` for what every host shares.

/// The host for macOS, `host-macos`.
pub use host_macos as macos;

/// The driven window of the desktop program's host on its platform, for running a script against the real program.
///
/// It is `host_linux::DrivenWindow` on Linux and `host_macos::DrivenWindow` on macOS, with the same calls, beside the
/// host abilities that host reports (`docs/design/driving-a-host.md`).
///
/// A call that the platform's host cannot take, such as a key on macOS or a move of a scroller on Linux, which owns
/// none, is dropped there with a line in the frame log and answered as ignored, as the host itself would answer it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod driven {
    #[cfg(target_os = "macos")]
    pub use crate::macos::{
        DrivenWindow, DrivenWindowError, DrivenWindowOptions, MACOS_ABILITIES as HOST_ABILITIES,
    };
    #[cfg(target_os = "linux")]
    pub use host_linux::HOST_ABILITIES;
    #[cfg(target_os = "linux")]
    pub use host_linux::{DrivenWindow, DrivenWindowOptions, RunError as DrivenWindowError};

    /// How far each channel of each pixel of a frame the driven window presents may differ from the processor
    /// renderer's: both desktop hosts draw on the graphics card (`docs/design/scripts.md`).
    pub const FRAME_CHANNEL_TOLERANCE: u8 = drawing_vello::GRAPHICS_CARD_CHANNEL_DIFFERENCE;
    pub use host_shared::{InputMethodEvent, WheelDelta};
}
/// The one window of a desktop program, on its platform's own host: `host-linux` on Linux and [`macos`] on macOS.
///
/// A program that runs on both calls [`window::run`] with [`window::WindowOptions`] and finds its data and cache
/// folders with [`window::data_folder`] and [`window::cache_folder`], and never asks which platform it runs on.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod window {
    #[cfg(target_os = "macos")]
    pub use crate::macos::{WindowOptions, cache_folder, data_folder, run};
    #[cfg(target_os = "linux")]
    pub use host_linux::{WindowOptions, cache_folder, data_folder, run};
}
