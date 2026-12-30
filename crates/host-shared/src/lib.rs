//! What every host shares: the frame log, what a host does for a first use, the rules for where an app's data
//! folder and the platform's emoji font are, the files of the platform's own font, the preferences a host reports
//! while it reads none from its platform, the offsets from UTC from 1970 to 2100 of a compiled zone file (`TZif`)
//! and of a zone the platform answers one time at a time, the traits a host's clipboard, haptics, key store,
//! segmented controls and spell checker stand behind, the input method's events and the wheel's deltas, the presses a menu, an alert or a
//! day picker of the platform's takes from the app, the rules for wakes from another thread, what a host puts in
//! place of text just typed, and the time a thread itself has worked, with the one offer of it to the time limit on a
//! derived value that every host makes.
//!
//! None of it calls a platform's libraries but the thread's processor clock, read through `rustix` on every platform
//! a host runs on, so all of it is built and tested on every platform.

/// Where each platform keeps an app's data folder, as pure functions of what the environment holds.
///
/// The rule for Linux, macOS and iOS can each be tested on Linux against made-up paths. The data folder each host
/// offers applies the rule for its own platform to this process's environment.
pub mod data_folder;
/// Where each platform keeps its colour emoji font, which the app draws emoji in.
///
/// A file named here is opened, never searched for: the system's fonts are not scanned.
pub mod emoji_font;
mod fallback_preferences;
mod first_use;
mod frame_log;
mod key_store_check;
mod offset_changes;
mod platform_clipboard;
mod platform_input;
mod platform_key_store;
mod platform_spell_checker;
mod presses_under_shown_by_platform;
/// The files of the platform's own font, on macOS and iOS.
pub mod system_font;
mod thread_wakes;
mod thread_working_time;
mod typed_text_replacements;
mod warm_up;
/// The offsets from UTC a compiled zone file of the platform's gives, from 1970 to 2100.
pub mod zone_file;
/// The offsets from UTC from 1970 to 2100 of a zone the platform answers one time at a time, as Apple's does.
pub mod zone_walk;

pub use fallback_preferences::fallback_preferences;
pub use first_use::{FirstUse, FirstUseArrangement};
pub use frame_log::{
    FrameLog, FrameLogClocks, FramesDrawnBy, GraphicsCardPreparation, LayerDrawingParts,
};
pub use key_store_check::{
    KEY_STORE_CHECK_ACCOUNT, KeyStoreCheck, UnavailableKeyStore, check_key_store,
};
pub use platform_clipboard::{
    PlatformClipboard, PlatformHaptics, PlatformSegmentedControls, PlatformServices, service_result,
};
pub use platform_input::{InputMethodEvent, WheelDelta};
pub use platform_key_store::{PlatformKeyStore, SecretWrite};
pub use platform_spell_checker::{
    MisspelledWordsFound, PlatformSpellChecker, PlatformSpellingSuggester, ReplacementsAskedFor,
    SpellingsSuggested, TypedTextReplaced,
};
pub use presses_under_shown_by_platform::PressesUnderShownByPlatform;
pub use thread_wakes::ThreadWakes;
pub use thread_working_time::{offer_thread_working_time_to_time_limit, thread_working_time};
pub use typed_text_replacements::{
    CheckerReplacements, TypingSwitches, capital_at_sentence_start, capital_for_i,
    capitals_for_each_i, stretches_of_characters, typed_text_replacements,
};
pub use warm_up::{AppActivity, WarmUp};
