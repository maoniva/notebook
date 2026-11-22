mod child_scroll_views;
mod key_rule;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod layer_drawing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod main_thread_wake;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod pasteboard_types;
mod scroller_host;
mod utf16_document;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod wake_timer;

#[cfg(any(target_os = "macos", target_os = "ios"))]
use std::path::PathBuf;

pub use child_scroll_views::{ChildScrollView, ChildScrollViews};
pub use key_rule::{KeyFacts, KeyTaker};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use layer_drawing::LayerDrawing;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) use main_thread_wake::MainThreadWake;
#[cfg(target_os = "ios")]
pub(crate) use main_thread_wake::{release_arc, retain_arc};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) use pasteboard_types::pasteboard_type;
pub use scroller_host::{ScrollViewPlace, ScrollerChange, ScrollerHost, StartingState, ViewSize};
pub use utf16_document::{MarkedText, ParagraphLines, Utf16Clause};
pub use utf16_document::{Utf16Document, Utf16Range, Utf16Rect};
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) use wake_timer::WakeTimer;

#[cfg(any(target_os = "macos", target_os = "ios"))]
use host_shared::data_folder::{DataFolderEnvironment, apple_data_folder};

/// The data folder of the app named `identifier`, such as `com.example.app`, as [`apple_data_folder`] finds it in
/// this process's environment.
#[cfg(any(target_os = "macos", target_os = "ios"))]
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    apple_data_folder(identifier, &DataFolderEnvironment::of_process())
}
