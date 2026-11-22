//! What every host shares: the frame log, the rules for where an app's data folder is, the preferences a host
//! reports while it reads none from its platform, the traits a host's clipboard and haptics stand behind, the input
//! method's events and the wheel's deltas, and the rules for wakes from another thread.
//!
//! None of it calls a platform's libraries, so all of it is built and tested on every platform.

/// Where each platform keeps an app's data folder, as pure functions of what the environment holds.
///
/// The rule for Linux, macOS and iOS can each be tested on Linux against made-up paths. The data folder each host
/// offers applies the rule for its own platform to this process's environment.
pub mod data_folder;
mod fallback_preferences;
mod frame_log;
mod platform_clipboard;
mod platform_input;
mod thread_wakes;

pub use fallback_preferences::fallback_preferences;
pub use frame_log::FrameLog;
pub use platform_clipboard::{PlatformClipboard, PlatformHaptics, service_result};
pub use platform_input::{InputMethodEvent, WheelDelta};
pub use thread_wakes::ThreadWakes;
