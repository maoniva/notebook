//! The test host: a host with no window that a test feeds input and reads frames from.
//!
//! [`TestHost`] runs any [`App`](host_contract::App) and plays the host's side of every rule in
//! `docs/design/host-contract.md`, so a test runs against the same promises a real host keeps. Time moves only
//! when the test says, so the same test gives the same frames on every run. A broken promise of the app's panics,
//! which fails the test.

mod checked_document;
mod image;
mod input_system;
mod ios;
mod key_store;
mod linux_desktop;
mod macos_desktop;
mod spell_checker;
mod test_host;

pub use checked_document::CheckedDocument;
pub use image::{draw_device_image, draw_image, draw_over_selection_image};
pub use ios::ios_state;
pub use key_store::TestKeyStore;
pub use linux_desktop::linux_desktop_state;
pub use macos_desktop::macos_desktop_state;
pub use spell_checker::{PlatformReplacementKind, TestSpellChecker};
pub use test_host::{
    KeyboardOverSheet, NumberedSlot, PLATFORM_SEGMENTED_CONTROL_SIZE, PLATFORM_WHEEL_LINE,
    PlatformGesture, PlatformGesturesOfTouch, TestHost, WindowGrowthAsked,
};
