mod driven_window;
mod menu_window_watch;
mod native_reference;
mod scroll_playing;
mod scroll_tracer;
mod scroll_tracing;
mod trace_steps;

use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};

pub use driven_window::{DrivenWindow, DrivenWindowError, DrivenWindowOptions};
pub use native_reference::{ReferenceWindow, run as run_native_reference};
pub use scroll_tracer::ScrollTracer;
pub use scroll_tracing::{finish as finish_trace, note_frame_contents, note_frame_menu};

/// Puts `window` in front of its app's windows in whichever Space is active, over an app in full screen too, for a
/// window that measures or is driven: one that cannot be seen gets no drawable from the graphics card, so it would
/// draw no frames.
pub fn keep_in_sight(window: &NSWindow) {
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window.orderFrontRegardless();
}
