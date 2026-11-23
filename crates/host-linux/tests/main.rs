//! Tests of `host-linux` through its public interface, driving small apps.
#![cfg(target_os = "linux")]

mod clipboard;
mod input_method;
mod typing;
mod window_host;
mod window_place;
