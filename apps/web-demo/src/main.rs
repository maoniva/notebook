//! PROTOTYPE, throwaway: the browser's page calls the `wd_` functions with its events and once a screen refresh.
#![allow(missing_docs, dead_code, unused_imports, unsafe_code, clippy::all, clippy::pedantic, clippy::nursery)]

mod linux;
mod time_zone_files;
mod timed_parts;
mod window_host;
mod window_placing;

#[cfg(target_os = "emscripten")]
mod page;

fn main() {}
