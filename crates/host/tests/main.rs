//! Tests of `host` through its public interface, driving small apps.

mod handle_edge_scrolling;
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
