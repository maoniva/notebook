//! Runs any app that implements the host contract, with one folder per platform.
//!
//! [`desktop`] is the host for Linux and, at first, macOS: one window through winit, whose frames are drawn on the
//! processor with `drawing-cpu` and presented through softbuffer.

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod desktop;
