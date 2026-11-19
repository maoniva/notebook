//! Tests of `host` through its public interface, driving small apps.

mod recording_app;
mod scroller_host;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod window_host;
