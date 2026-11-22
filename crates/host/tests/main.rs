//! Tests of `host` through its public interface, driving small apps.

#[cfg(target_os = "linux")]
mod clipboard;
mod handle_edge_scrolling;
#[cfg(target_os = "linux")]
mod input_method;
mod macos_host;
mod macos_keys;
#[cfg(target_os = "macos")]
mod macos_pasteboard;
mod one_present_per_commit;
mod refresh_rates;
mod scroll_comparison;
mod scroller_host;
mod scroller_host_keyboard;
mod scroller_host_requests;
mod scroller_host_text_input;
#[cfg(target_os = "linux")]
mod typing;
#[cfg(target_os = "linux")]
mod window_host;
#[cfg(target_os = "linux")]
mod window_place;
