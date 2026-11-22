//! The host for macOS, written in Rust on `AppKit`.
//!
//! [`run`] opens one window with no title bar and runs an app in it, in an `NSScrollView` that the host owns and
//! whose place it reports to the app through a `host_apple::ScrollerHost`. What the host can say about `AppKit`
//! without `AppKit`, such as how the scroll view is moving ([`ScrollerMotionTracker`]) and what the title bar
//! covers, is built on every platform and tested on Linux, as the iOS host's is. On other platforms [`run`] returns
//! [`RunError::NotMacos`] at once, and [`data_folder`] gives `None`.

#[cfg(target_os = "macos")]
mod application;
#[cfg(target_os = "macos")]
mod child_scroll_views;
#[cfg(target_os = "macos")]
mod driven_window;
#[cfg(target_os = "macos")]
mod host_input;
#[cfg(target_os = "macos")]
mod host_view;
#[cfg(target_os = "macos")]
mod host_views;
mod key_presses;
#[cfg(target_os = "macos")]
mod native_reference;
#[cfg(target_os = "macos")]
mod pasteboard;
mod screen_region;
mod scroll_comparison;
mod scroll_frame_timing;
mod scroll_input;
#[cfg(target_os = "macos")]
mod scroll_playing;
mod scroll_trace;
#[cfg(target_os = "macos")]
mod scroll_tracer;
#[cfg(target_os = "macos")]
mod scroll_tracing;
#[cfg(target_os = "macos")]
mod scroll_view;
mod scroller_motion;
mod selection_drag_holds;
mod text_commands;
#[cfg(target_os = "macos")]
mod text_input_client;
mod window_placing;
#[cfg(target_os = "macos")]
mod window_watcher;

use std::path::PathBuf;
use std::time::Instant;

use geometry::{Insets, pixels_from_f64};
use host_contract::{
    App, EditMenu, Haptics, HostAbilities, KeyConventions, PointerKind, Scrolling,
};

#[cfg(target_os = "macos")]
pub use driven_window::{DrivenWindow, DrivenWindowError, DrivenWindowOptions};
pub use key_presses::{
    KeyTaker, PlatformKey, key_code_of, key_event, modifier_flags, modifiers_of_flags,
};
#[cfg(target_os = "macos")]
pub use pasteboard::Pasteboard;
pub use screen_region::{ScreenRegion, WINDOW_REGION_VARIABLE};
pub use scroll_comparison::{
    LATE_FRAMES_BEYOND_THE_NATIVE_VIEW, ScrollComparison, ScrollTraceSummary, compare, summarize,
};
pub use scroll_input::{SCROLL_NAMES, ScrollInputStep, ScrollTraceOptions, named_scroll};
pub use scroll_trace::{ScrollTrace, ScrollTraceEntry, UnreadableTraceLine};
pub use scroller_motion::{ScrollEventPhase, ScrollerMotionTracker};
pub use selection_drag_holds::{SAME_SELECTION_DRAG_WITHIN, SelectionDragHold};
pub use text_commands::{standard_selector, text_command_for_selector};
pub use window_placing::{AppKitWindowFrame, frame_top_left, window_place};
#[cfg(target_os = "macos")]
pub use window_watcher::{WindowWatcher, watch_windows};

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
    edit_menu: EditMenu::None,
    paste_control: host_contract::PasteControl::Drawn,
    covered_top: host_contract::CoveredTop::Backed,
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
    /// The app's own cache folder. The macOS host keeps nothing there: wgpu keeps no compiled pipelines on Metal,
    /// and Metal keeps the shaders it compiled in a cache of its own for each app (`docs/not-yet.md`).
    pub cache_folder: Option<PathBuf>,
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

/// Why [`run`] returned without running the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The program does not run on macOS.
    NotMacos,
    /// No graphics card could draw the app's frames, for the reason the graphics library gave.
    GraphicsCardUnavailable(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotMacos => NotMacos.fmt(f),
            Self::GraphicsCardUnavailable(why) => write!(f, "the graphics card cannot draw: {why}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Opens one window and runs `app` in it until the app closes it, then returns `Ok`. On a platform other than
/// macOS it returns [`RunError::NotMacos`] at once.
///
/// The app is started once the window's content view is first laid out. Its frames are drawn on the graphics card
/// in the content view's layout pass that follows each request for one or move of the scroll view, and reach the
/// screen with the same commit as the scroll view's move.
///
/// # Errors
///
/// Returns [`RunError::NotMacos`] on every platform but macOS, and [`RunError::GraphicsCardUnavailable`] when no
/// graphics card can draw.
pub fn run<A: App + 'static>(app: A, options: WindowOptions) -> Result<(), RunError> {
    #[cfg(target_os = "macos")]
    {
        application::run(Box::new(app), options)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, options);
        Err(RunError::NotMacos)
    }
}

/// Why a scroll trace was not recorded.
#[derive(Debug)]
pub enum ScrollTraceError {
    /// The app did not run, as [`run`] says.
    Run(RunError),
    /// The trace's file could not be written.
    Unwritten(std::io::Error),
}

impl std::fmt::Display for ScrollTraceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Run(why) => why.fmt(f),
            Self::Unwritten(error) => write!(f, "the scroll trace cannot be written: {error}"),
        }
    }
}

impl std::error::Error for ScrollTraceError {}

/// Runs `app` as [`run`] does, and records a scroll trace of its window as `trace` says.
///
/// The trace holds the scroll view's moves, each scroll event and drag of the knob, each frame drawn, each commit to
/// the screen and each refresh of the display, while the scroll `trace` gives is played inside the program. It
/// returns once the window is closed and the trace is written.
///
/// # Errors
///
/// Returns [`ScrollTraceError::Run`] when the app did not run, as on every platform but macOS, and
/// [`ScrollTraceError::Unwritten`] when the trace cannot be written.
pub fn trace_scrolling<A: App + 'static>(
    app: A,
    options: WindowOptions,
    trace: ScrollTraceOptions,
) -> Result<(), ScrollTraceError> {
    #[cfg(target_os = "macos")]
    {
        window_watcher::watch_windows(scroll_tracer::ScrollTracer::new(trace));
        application::run(Box::new(app), options).map_err(ScrollTraceError::Run)?;
        scroll_tracing::finish()
            .map(|_| ())
            .map_err(ScrollTraceError::Unwritten)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, options, trace);
        Err(ScrollTraceError::Run(RunError::NotMacos))
    }
}

/// What a frame the app drew showed, which a program that knows its app reports for a scroll trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameContents {
    /// How many items of its content the frame drew in the viewport.
    pub drawn_items: u32,
    /// How far past an end of its content the frame drew its content, in points: below the end when positive, above
    /// the start when negative.
    pub bounce: i32,
    /// Whether the frame was the last one drawn, kept while the app reads far content.
    pub kept: bool,
}

/// Adds what the frame the app just drew showed to the scroll trace being recorded, if one is.
///
/// A program calls it from its app's `draw_frame`, so the entry comes just before the host's own entry for drawing
/// that frame.
#[cfg(target_os = "macos")]
pub fn note_frame_contents(contents: FrameContents) {
    scroll_tracing::note_frame_contents(contents);
}

/// Does nothing on every platform but macOS, which alone records scroll traces.
#[cfg(not(target_os = "macos"))]
pub const fn note_frame_contents(_contents: FrameContents) {}

/// Shows `text` in the platform's own `NSTextView` at `text_size` points, in the same kind of window and scroll view
/// as [`run`], and records a scroll trace of it as [`trace_scrolling`] does, to compare with the app's.
///
/// # Errors
///
/// As [`trace_scrolling`].
pub fn trace_native_scrolling(
    text: &str,
    options: &WindowOptions,
    text_size: f64,
    trace: ScrollTraceOptions,
) -> Result<(), ScrollTraceError> {
    #[cfg(target_os = "macos")]
    {
        let size = objc2_foundation::NSSize::new(
            f64::from(options.surface_size.width),
            f64::from(options.surface_size.height),
        );
        let window = native_reference::ReferenceWindow {
            title: &options.title,
            size,
            text_size,
        };
        native_reference::run(text, &window, trace).map_err(ScrollTraceError::Unwritten)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (text, options, text_size, trace);
        Err(ScrollTraceError::Run(RunError::NotMacos))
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
pub use host_apple::data_folder;

/// The data folder of an app on macOS, which is `None` on every other platform.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub const fn data_folder(_identifier: &str) -> Option<PathBuf> {
    None
}

/// The cache folder of the app named `identifier` on macOS, as [`host_shared::data_folder::apple_cache_folder`] finds it
/// in this process's environment.
#[cfg(target_os = "macos")]
#[must_use]
pub fn cache_folder(identifier: &str) -> Option<PathBuf> {
    host_shared::data_folder::apple_cache_folder(
        identifier,
        &host_shared::data_folder::DataFolderEnvironment::of_process(),
    )
}

/// The cache folder of an app on macOS, which is `None` on every other platform.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub const fn cache_folder(_identifier: &str) -> Option<PathBuf> {
    None
}
