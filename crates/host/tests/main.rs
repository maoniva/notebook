//! Tests of `host` through its public interface, driving small apps.

#[cfg(target_os = "linux")]
mod clipboard;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod data_folder;
#[cfg(target_os = "linux")]
mod input_method;
mod macos_host;
mod recording_app;
mod scroll_comparison;
mod scroller_host;
#[cfg(target_os = "linux")]
mod typing;
#[cfg(target_os = "linux")]
mod window_host;
#[cfg(target_os = "linux")]
mod window_place;
