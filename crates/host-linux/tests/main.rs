//! Tests of `host-linux` through its public interface, driving small apps.
#![cfg(target_os = "linux")]

mod clipboard;
mod input_method;
mod key_store;
#[cfg(feature = "part-timing")]
mod part_timing;
mod scratch_folder;
mod time_zone;
mod typing;
mod window_host;
mod window_place;
