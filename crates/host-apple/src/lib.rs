//! What the macOS and iOS hosts share: the rules for an app in a scroll view the host owns, and how it draws.
//!
//! Drawing is on the graphics card onto a Metal layer for each surface a frame needs ([`LayerDrawing`]). The data folder is here too, the key
//! store in the keychain ([`SyncedKeychain`]) with, on the Mac, whether the app is signed to reach it, and the
//! offsets of the system's time zone, and the names of the system's symbols for a menu's pictures.
//!
//! [`ScrollerHost`] is built on every platform, so that both hosts' rules are tested on Linux; the parts that talk to
//! Apple's libraries are built for macOS and iOS alone.

mod child_scroll_views;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod event_times;
mod key_rule;
#[cfg(target_os = "macos")]
mod keychain_signing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod main_thread_wake;
mod menu_symbols;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod pasteboard_types;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod platform_ranges;
mod scroller_host;
mod surface_reuse;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod synced_keychain;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod system_time_zone;
mod utf16_document;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod wake_timer;
mod warm_up_steps;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod warm_up_thread;

#[cfg(any(target_os = "macos", target_os = "ios"))]
use std::path::PathBuf;

pub use child_scroll_views::{ChildScrollView, ChildScrollViews};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use event_times::time_since_event;
pub use key_rule::{KeyFacts, KeyTaker};
#[cfg(target_os = "macos")]
pub use keychain_signing::signed_for_keychain;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use layer_drawing::{
    AreaSurfaces, DrawnOntoSurfaces, FinishedFrame, FinishedFrames, LayerDrawing, NotPresented,
    UpperSurfaceShown, WarmUpStep, WarmUpViewDrawn, note_graphics_card_ready,
};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use main_thread_wake::{MainThreadWake, release_arc, retain_arc};
pub use menu_symbols::menu_symbol_name;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use pasteboard_types::pasteboard_type;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use platform_ranges::{bytes_of_platform_range, platform_range};
pub use scroller_host::{
    AlertsToFollow, DayPickersToFollow, MenuEnd, MenusToFollow, ScrollViewPlace, ScrollerChange,
    ScrollerHost, SheetChange, ShownByPlatformToFollow, SlotArea, SlotInArea, StartingState,
    ViewSize, WindowChange,
};
pub use surface_reuse::kept_surfaces_to_draw_on;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use synced_keychain::SyncedKeychain;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use system_time_zone::{system_time_zone_offsets, watch_system_time_zone};
pub use utf16_document::{MarkedText, ParagraphLines, Utf16Clause};
pub use utf16_document::{Utf16Document, Utf16Range, Utf16Rect};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use wake_timer::WakeTimer;

#[cfg(any(target_os = "macos", target_os = "ios"))]
use host_shared::data_folder::{DataFolderEnvironment, apple_data_folder};

/// The data folder of the app named `identifier`, such as `com.example.app`, as [`apple_data_folder`] finds it in
/// this process's environment.
#[cfg(any(target_os = "macos", target_os = "ios"))]
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    apple_data_folder(identifier, &DataFolderEnvironment::of_process())
}
