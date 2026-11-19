#[cfg(target_os = "macos")]
mod application;
#[cfg(target_os = "macos")]
mod host_view;
#[cfg(target_os = "macos")]
mod scroll_view;
mod scroller_motion;

#[cfg(not(target_os = "macos"))]
use std::path::PathBuf;
use std::time::Instant;

use geometry::{Insets, pixels_from_f64};
use host_contract::{App, Haptics, HostAbilities, KeyConventions, PointerKind, Scrolling};

pub use scroller_motion::{ScrollEventPhase, ScrollerMotionTracker};

/// What the macOS host does itself: it owns a scroll view. The app draws the caret and the selection and runs the
/// selection gestures.
pub const MACOS_ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostScroller,
    key_conventions: KeyConventions::CommandKey,
    haptics: Haptics::NotPlayed,
};

/// How [`run`] opens its window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// The window's title, which the window does not show but the Dock and the window list do.
    pub title: String,
    /// The size of the window's inside when it opens, in pixels, which the person may change.
    pub surface_size: geometry::Size,
    /// When given, the moment the program started. A line then goes to standard error for that moment, for the
    /// moment [`run`] is called, when the platform has launched the app, when the window is made and for each frame
    /// presented, with the time since the program started, the wall clock and how long each frame took, and for
    /// each move of the scroll view, for measuring.
    pub frame_log: Option<Instant>,
}

/// Why [`run`] returned at once: the program does not run on macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotMacos;

impl std::fmt::Display for NotMacos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the macOS host runs only on macOS")
    }
}

impl std::error::Error for NotMacos {}

/// Opens one window and runs `app` in it until the app closes it, then returns `Ok`. On a platform other than
/// macOS it returns [`NotMacos`] at once.
///
/// The app is started once the window's content view is first laid out. Its frames are drawn on the processor in
/// the content view's layout pass that follows each request for one or move of the scroll view, in step with the
/// platform's own commit.
///
/// # Errors
///
/// Returns [`NotMacos`] on every platform but macOS.
pub fn run<A: App + 'static>(app: A, options: WindowOptions) -> Result<(), NotMacos> {
    #[cfg(target_os = "macos")]
    {
        application::run(Box::new(app), options);
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, options);
        Err(NotMacos)
    }
}

/// What the title bar covers of a window whose content reaches its top.
///
/// That is the band above the window's `contentLayoutRect`, where `content_height` and `content_layout_height` are
/// the heights of the content view and of that rectangle, in points.
#[must_use]
pub fn covered_by_title_bar(content_height: f64, content_layout_height: f64) -> Insets {
    Insets {
        top: pixels_from_f64((content_height - content_layout_height).max(0.0)),
        ..Insets::ZERO
    }
}

#[cfg(target_os = "macos")]
pub use crate::apple::data_folder;

/// The data folder of an app on macOS, which is `None` on every other platform.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub const fn data_folder(_identifier: &str) -> Option<PathBuf> {
    None
}
