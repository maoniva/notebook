//! Tests of `host-apple` through its public interface, driving small apps.

mod apple_child_scroll_views;
mod apple_key_rule;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod commands_failed;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod continuous_corner;
mod failed_frames;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod kept_images;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing_support;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod system_time_zone;
mod utf16_document;
