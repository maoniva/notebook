//! Tests of `host-macos` through its public interface, driving small apps.

mod macos_host;
mod macos_keys;
#[cfg(target_os = "macos")]
mod macos_pasteboard;
mod scroller_host_requests;
