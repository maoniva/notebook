//! The host for macOS, written in Rust on `AppKit`.
//!
//! [`run`] opens one window with no title bar and runs an app in it, in an `NSScrollView` that the host owns and
//! whose place it reports to the app through a `host_apple::ScrollerHost`. What the host can say about `AppKit`
//! without `AppKit`, such as how the scroll view is moving ([`ScrollerMotionTracker`]) and what the title bar
//! covers, is built on every platform and tested on Linux, as the iOS host's is. On other platforms [`run`] returns
//! [`RunError::NotMacos`] at once, and [`data_folder`] gives `None`.
//!
//! With the feature `layer-switches`, which only the builds that measure frame layers turn on (rule 31),
//! `run_measuring_layers` runs an app with the renderer drawing layer groups as it is told.

#[cfg(target_os = "macos")]
mod application;
#[cfg(target_os = "macos")]
mod child_scroll_views;
mod host_input;
#[cfg(target_os = "macos")]
mod host_view;
#[cfg(target_os = "macos")]
mod host_views;
#[cfg(target_os = "macos")]
mod host_window;
mod key_presses;
mod key_store_check;
#[cfg(target_os = "macos")]
mod memory_pressure;
#[cfg(target_os = "macos")]
mod menu_bar;
#[cfg(target_os = "macos")]
mod pasteboard;
mod screen_region;
mod scroll_passing;
#[cfg(target_os = "macos")]
mod scroll_view;
mod scroller_motion;
#[cfg(target_os = "macos")]
mod system_spell_checker;
mod text_commands;
#[cfg(target_os = "macos")]
mod text_input_client;
#[cfg(target_os = "macos")]
mod trackpad_haptics;
mod window_chrome;
mod window_growing;
mod window_moving;
mod window_placing;
#[cfg(target_os = "macos")]
mod window_watcher;

/// What the host's window is made of, for a window that a program drives and for the platform's own text view in the
/// same window and scroll view, both of which `host-driving` builds from these parts.
///
/// Where keys go needs no `AppKit`, so it is built on every platform and tested on Linux.
pub mod parts {
    #[cfg(target_os = "macos")]
    pub use crate::application::{make_window, stop_application};
    pub use crate::host_input::{
        KeyRoute, KeysToApp, Typing, do_command, mouse_event, press_key, release_key,
    };
    #[cfg(target_os = "macos")]
    pub use crate::host_views::{
        HostViews, draw_frame, lay_out_pass, named_appearance, view_size_of,
    };
    #[cfg(target_os = "macos")]
    pub use crate::host_window::set_window_chrome_opacity;
    #[cfg(target_os = "macos")]
    pub use crate::scroll_view::{host_scroll_view, phase_of};
    #[cfg(target_os = "macos")]
    pub use crate::text_input_client::first_rect;
    #[cfg(target_os = "macos")]
    pub use crate::window_chrome::WINDOW_CHROME_OPACITY_UNTIL_ASKED;
}

use std::path::PathBuf;
use std::time::Instant;

#[cfg(not(feature = "layer-switches"))]
use drawing_skia::FrameLayerDrawing;
use geometry::{Insets, pixels_from_f64};
use host_contract::{
    App, EditMenu, Haptics, HostAbilities, KeyConventions, PointerKind, Scrolling, SpellChecker,
};

#[cfg(feature = "layer-switches")]
pub use drawing_skia::FrameLayerDrawing;
pub use host_shared::{FirstUse, FirstUseArrangement};
pub use key_presses::{
    KeyTaker, PlatformKey, key_code_of, key_event, modifier_flags, modifiers_of_flags,
};
pub use key_store_check::check_key_store;
#[cfg(target_os = "macos")]
pub use pasteboard::Pasteboard;
pub use screen_region::{ScreenRegion, WINDOW_REGION_VARIABLE};
pub use scroll_passing::{AcrossAxisGestures, AppKitScroll};
pub use scroller_motion::{ScrollEventPhase, ScrollerMotionTracker};
#[cfg(target_os = "macos")]
pub use system_spell_checker::SystemSpellChecker;
pub use text_commands::{standard_selector, text_command_for_selector};
#[cfg(target_os = "macos")]
pub use trackpad_haptics::TrackpadHaptics;
pub use window_chrome::{WindowChrome, WindowChromeChange, WindowEdgeParts, rim_density_scaled};
pub use window_growing::WindowGrowing;
pub use window_moving::{DragGoes, PressGoes, PressPlace, ReleaseGoes, WindowMoving};
pub use window_placing::{AppKitWindowFrame, frame_top_left, window_place};
#[cfg(target_os = "macos")]
pub use window_watcher::{WindowWatcher, watch_windows};

/// What the macOS host does itself when the app is not signed for the keychain, and in a window a script drives.
///
/// It owns a scroll view and plays haptics on the trackpad, and keeps no secrets. The app draws the caret and the
/// selection and runs the selection gestures.
pub const MACOS_ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostScroller,
    key_conventions: KeyConventions::CommandKey,
    haptics: Haptics::Played,
    edit_menu: EditMenu::None,
    paste_control: host_contract::PasteControl::Drawn,
    covered_top: host_contract::CoveredTop::Backed,
    secrets: host_contract::Secrets::Unavailable,
    window_growth: host_contract::WindowGrowth::EitherSide,
    spell_checker: SpellChecker::FindsAndReplaces,
    settings_platform: "macos",
};

/// What the macOS host does itself: [`MACOS_ABILITIES`], and when `signed_for_keychain`, keeping secrets in the
/// keychain iCloud Keychain syncs (`host_apple::SyncedKeychain`).
///
/// The app is signed for the keychain when its signature claims an application identifier, which a profile in the
/// bundle allows (`tools/bundle-mac-linux.sh`); one signed ad hoc cannot reach the keychain at all
/// (`docs/research/apple-synced-keychain.md`).
#[must_use]
pub const fn macos_abilities(signed_for_keychain: bool) -> HostAbilities {
    let mut abilities = MACOS_ABILITIES;
    if signed_for_keychain {
        abilities.secrets = host_contract::Secrets::Shared;
    }
    abilities
}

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
    /// The app's own cache folder. The macOS host keeps nothing there: Skia is given no cache of its compiled
    /// pipelines, and Metal keeps the shaders it compiled in a cache of its own for each app (`docs/not-yet.md`).
    pub cache_folder: Option<PathBuf>,
    /// What the host does so that the frames of a first use draw without a stutter. The macOS host warms up with the
    /// app's views when asked, one a step while the app is idle after its first frame, and keeps no pipelines, since
    /// Skia keeps none on the Mac (`docs/not-yet.md`).
    pub first_use: FirstUse,
    /// The app's own data folder. The macOS host keeps no secrets there: it keeps them in the keychain when the app
    /// is signed with a profile that lets it reach iCloud Keychain, and has no key store otherwise
    /// ([`macos_abilities`]).
    pub data_folder: Option<PathBuf>,
    /// A file for each frame presented drawn on the processor too, which the Linux host writes for a check of the
    /// real program. The macOS host writes none (`docs/not-yet.md`).
    pub processor_frame_file: Option<PathBuf>,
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
    run_with_layers_drawn(app, options, FrameLayerDrawing::default())
}

/// Runs `app` as [`run`] does, with the renderer drawing its layer groups as `layer_drawing` says, for a build that
/// measures frame layers.
///
/// # Errors
///
/// As [`run`].
#[cfg(feature = "layer-switches")]
pub fn run_measuring_layers<A: App + 'static>(
    app: A,
    options: WindowOptions,
    layer_drawing: FrameLayerDrawing,
) -> Result<(), RunError> {
    run_with_layers_drawn(app, options, layer_drawing)
}

fn run_with_layers_drawn<A: App + 'static>(
    app: A,
    options: WindowOptions,
    layer_drawing: FrameLayerDrawing,
) -> Result<(), RunError> {
    #[cfg(target_os = "macos")]
    {
        application::run(Box::new(app), options, layer_drawing)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, options, layer_drawing);
        Err(RunError::NotMacos)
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

/// Apple Color Emoji, [`host_shared::emoji_font::MACOS_EMOJI_FONT_FILE`], sized as Core Text sizes it, or `None`
/// when it is not there or on any platform other than macOS.
#[must_use]
pub fn emoji_font() -> Option<host_contract::EmojiFont> {
    let file = PathBuf::from(host_shared::emoji_font::MACOS_EMOJI_FONT_FILE);
    (cfg!(target_os = "macos") && file.is_file()).then_some(host_contract::EmojiFont {
        file,
        sizing: host_contract::EmojiFontSizing::CoreText,
    })
}

/// The files of San Francisco, the platform's own font, or `None` when they are not there or on any platform other
/// than macOS.
#[must_use]
pub fn system_font_files() -> Option<host_contract::SystemFontFiles> {
    cfg!(target_os = "macos")
        .then(|| host_shared::system_font::macos_system_font_files(std::path::Path::is_file))
        .flatten()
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
