//! Tests of `host-apple` through its public interface, driving small apps.

mod apple_child_scroll_views;
mod apple_key_rule;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod continuous_corner;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing_support;
mod menu_symbols;
mod surface_reuse;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod system_time_zone;
mod utf16_document;
