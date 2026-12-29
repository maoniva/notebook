mod awaited_menu_window;
mod comparison;
mod drawing_scenarios;
mod frame_budgets;
mod frame_timing;
mod menu_openings;
mod scroll_input;
mod scroll_playback;
mod selection_drag_holds;
mod trace_entries;

use geometry::Point;
use host_contract::App;

pub use awaited_menu_window::{AwaitedMenuWindow, MenuInput};
pub use comparison::{
    MacScrollingBudgets, ScrollComparison, ScrollTraceSummary, compare, summarize,
};
pub use frame_budgets::{FrameBudgetReport, MacFrameBudgets, hold_to_frame_budgets};
pub use host_macos::{FirstUse, FirstUseArrangement, RunError, ScrollEventPhase, WindowOptions};
pub use menu_openings::{MenuOpening, MenuOpenings, MenuOpeningsReport};
pub use scroll_input::{SCROLL_NAMES, ScrollInputStep, ScrollTraceOptions, named_scroll};
pub use scroll_playback::{RefreshPlay, ScrollPlayback};
pub use selection_drag_holds::{SAME_SELECTION_DRAG_WITHIN, SelectionDragHold};
pub use trace_entries::{MenuMoment, ScrollTrace, ScrollTraceEntry, UnreadableTraceLine};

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
        host_macos::watch_windows(crate::macos::ScrollTracer::new(trace, options.frame_log));
        host_macos::run(app, options).map_err(ScrollTraceError::Run)?;
        crate::macos::finish_trace()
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
    crate::macos::note_frame_contents(contents);
}

/// Does nothing on every platform but macOS, which alone records scroll traces.
#[cfg(not(target_os = "macos"))]
pub const fn note_frame_contents(_contents: FrameContents) {}

/// What a frame the app drew showed of the menu a run opens, which a program that knows its app reports for a scroll
/// trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameMenu {
    /// The middle of the menu's button in the app area, or `None` while the button does not show.
    pub button_middle: Option<Point>,
    /// Whether the frame drew any of the menu, which it never does where the platform shows the menu.
    pub shows: bool,
}

/// Tells the scroll trace being recorded, if one is, what the frame the app just drew showed of its menu.
///
/// The run's [`ScrollInputStep::MenuButtonClick`] goes to the button's middle, and the trace holds when a menu the
/// frames draw is first shown and when it has gone. When a menu of the platform's is, the trace sees by itself.
#[cfg(target_os = "macos")]
pub fn note_frame_menu(menu: FrameMenu) {
    crate::macos::note_frame_menu(menu);
}

/// Does nothing on every platform but macOS, which alone records scroll traces.
#[cfg(not(target_os = "macos"))]
pub const fn note_frame_menu(_menu: FrameMenu) {}

/// Shows `text` in the platform's own `NSTextView` and records a scroll trace of it, to compare with the app's.
///
/// The text is at `text_size` points, in the same kind of window and scroll view as `host_macos::run`'s, and the trace
/// is recorded as [`trace_scrolling`] records it.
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
        let window = crate::macos::ReferenceWindow {
            title: &options.title,
            size,
            text_size,
        };
        crate::macos::run_native_reference(text, &window, trace)
            .map_err(ScrollTraceError::Unwritten)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (text, options, text_size, trace);
        Err(ScrollTraceError::Run(RunError::NotMacos))
    }
}
