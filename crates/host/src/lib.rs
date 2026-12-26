//! The one window of a desktop program, on its platform's own host: `host-linux` on Linux and `host-macos` on macOS.
//!
//! A program that runs on both platforms takes its window from [`window`] and never asks which platform it runs on.
//! Each host is a crate of its own: `host-linux`, `host-macos` and `host-ios`, with `host-apple` for what the two
//! Apple hosts share and `host-shared` for what every host shares.

/// The one window of a desktop program, on its platform's own host: `host-linux` on Linux and `host-macos` on macOS.
///
/// A program that runs on both calls [`window::run`] with [`window::WindowOptions`], finds its data and cache
/// folders with [`window::data_folder`] and [`window::cache_folder`], the platform's emoji font with
/// [`window::emoji_font`] and its own font's files with [`window::system_font_files`], checks the host's key store with
/// [`window::check_key_store`], and never asks which platform it runs on.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod window {
    #[cfg(target_os = "linux")]
    pub use host_linux::{
        FirstUse, FirstUseArrangement, WindowOptions, cache_folder, check_key_store, data_folder,
        emoji_font, run, system_font_files,
    };
    #[cfg(all(target_os = "linux", feature = "layer-switches"))]
    pub use host_linux::{FrameLayerDrawing, run_measuring_layers};
    #[cfg(target_os = "macos")]
    pub use host_macos::{
        FirstUse, FirstUseArrangement, WindowOptions, cache_folder, check_key_store, data_folder,
        emoji_font, run, system_font_files,
    };
    #[cfg(all(target_os = "macos", feature = "layer-switches"))]
    pub use host_macos::{FrameLayerDrawing, run_measuring_layers};
}
