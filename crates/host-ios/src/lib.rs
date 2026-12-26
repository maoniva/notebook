//! The host for iOS, written in Rust on `UIKit`.
//!
//! [`run`] runs an app in the app's one scene, in a `UIScrollView` that the host owns and whose place it reports to
//! the app through a `host_apple::ScrollerHost`.
//!
//! The crate is built on every platform, not only on iOS, so that its logic is compiled and tested on Linux with the
//! rest of the workspace; only the parts that talk to `UIKit` are built for iOS alone. That is a decision, and its
//! cost is stand-ins on other platforms: [`run`] and [`check_key_store`] return [`NotIos`] at once, and [`data_folder`]
//! gives `None`.
//!
//! With the feature `layer-switches`, which only the build that measures frame layers turns on (rule 31),
//! `run_measuring_layers` runs an app with the renderer drawing layer groups as it is told.

#[cfg(target_os = "ios")]
mod application;
mod caret_tap;
#[cfg(target_os = "ios")]
mod commit_ends;
mod edge_scrolling;
mod floating_caret;
#[cfg(target_os = "ios")]
mod frame_drawing;
mod frame_watcher;
#[cfg(target_os = "ios")]
mod key_presses;
mod key_store_check;
#[cfg(target_os = "ios")]
mod keyboard_following;
mod keyboard_tops;
mod layout_pass_work;
#[cfg(target_os = "ios")]
mod line_tokenizer;
mod misspelled_in_every_language;
mod one_present_per_commit;
#[cfg(target_os = "ios")]
mod paste_control;
#[cfg(target_os = "ios")]
mod platform_services;
mod refresh_rate;
mod scene_watcher;
#[cfg(target_os = "ios")]
mod scroll_view;
mod scroll_view_activity;
#[cfg(target_os = "ios")]
mod system_text_checker;
#[cfg(target_os = "ios")]
mod text_input_view;

/// The size of body text the iOS host reports in its preferences, in points, which the platform's own text views
/// also show at.
pub const IOS_BODY_TEXT_SIZE: u16 = 17;
#[cfg(target_os = "ios")]
mod text_positions;
mod typing_turn;

pub use caret_tap::{
    CARET_TAP_ABOVE_AND_BELOW, CARET_TAP_MOVEMENT, CARET_TAP_SIDEWAYS, CaretPlace, CaretTap,
    DOUBLE_TAP_INTERVAL, FingerPoint,
};
#[cfg(feature = "layer-switches")]
pub use drawing_skia::FrameLayerDrawing;
pub use edge_scrolling::{
    EdgeScrollRules, EdgeScrolling, FLOATING_CARET_BOTTOM_BAND, FLOATING_CARET_EDGE_RULES,
    FLOATING_CARET_TOP_BAND, HANDLE_BOTTOM_REACH, HANDLE_EDGE_RULES, HANDLE_EDGE_SCROLL_SPEEDS,
    HANDLE_TOP_BAND, SeenSpan,
};
pub use floating_caret::{
    CaretBox, FLOATING_CARET_WIDTH, FloatingCaret, GHOST_CARET_DISTANCE, GHOST_CARET_FADE_SECONDS,
    TEXT_CARET_LAYER_NAME, TextCaretLook, TextShown,
};
pub use frame_watcher::{FrameCause, FrameTimes, FrameWatcher, watch_frames};
pub use host_shared::{FirstUse, FirstUseArrangement};
pub use key_store_check::check_key_store;
pub use keyboard_tops::KeyboardTops;
pub use layout_pass_work::LayoutPassWork;
pub use misspelled_in_every_language::{languages_checked, misspelled_in_every_language};
pub use one_present_per_commit::{AfterCommit, OnePresentPerCommit, PresentChoice};
#[cfg(target_os = "ios")]
pub use refresh_rate::moving_display_link;
pub use refresh_rate::{MOVING_REFRESH_RATES, RefreshRates};
#[cfg(target_os = "ios")]
pub use scene_watcher::AppScene;
pub use scene_watcher::SceneWatcher;
pub use scroll_view_activity::{ScrollViewActivity, ScrollViewMotion};
use std::path::PathBuf;
use std::time::Instant;
pub use typing_turn::TypingTurn;

#[cfg(not(feature = "layer-switches"))]
use drawing_skia::FrameLayerDrawing;
use host_contract::{
    App, EditMenu, Haptics, HostAbilities, KeyConventions, PointerKind, Scrolling, SpellChecker,
};

/// What the iOS host does itself: the platform draws the caret and the selection and runs the selection gestures,
/// and the host owns a scroll view.
pub const IOS_ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Finger,
    draws_caret: true,
    draws_selection: true,
    handles_selection_gestures: true,
    scrolling: Scrolling::HostScroller,
    key_conventions: KeyConventions::CommandKey,
    haptics: Haptics::Played,
    edit_menu: EditMenu::OnRequest("Open iOS Menu"),
    paste_control: host_contract::PasteControl::Platform,
    covered_top: host_contract::CoveredTop::TextOnly,
    secrets: host_contract::Secrets::Shared,
    window_growth: host_contract::WindowGrowth::Never,
    spell_checker: SpellChecker::FindsWords,
    settings_platform: "ios",
};

/// How [`run`] starts the app.
#[derive(Default)]
pub struct IosOptions {
    /// When given, the moment the program started. A line then goes to standard error for that moment, for the
    /// moment [`run`] is called, when the platform has launched the app and made its view, and for each frame
    /// presented, with the time since the program started, the wall clock and how long each frame took, for
    /// measuring.
    pub frame_log: Option<Instant>,
    /// When given, what is told of the app's scene when it connects, such as a tool that drives a text input
    /// scenario. A program that ships gives none.
    pub scene_watcher: Option<Box<dyn SceneWatcher>>,
    /// What the host does so that the first frames draw without a stutter: whether it warms up with the app's
    /// views once the first frame is presented, one view a step while the scroll view is settled
    /// ([`ScrollViewActivity`]). Skia keeps no compiled pipelines on Metal, so `keep_pipelines` is not read
    /// (`docs/not-yet.md`).
    pub first_use: FirstUse,
}

impl std::fmt::Debug for IosOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IosOptions")
            .field("frame_log", &self.frame_log)
            .field("scene_watcher", &self.scene_watcher.is_some())
            .field("first_use", &self.first_use)
            .finish()
    }
}

/// Why [`run`] returned: the program does not run on iOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotIos;

impl std::fmt::Display for NotIos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the iOS host runs only on iOS")
    }
}

impl std::error::Error for NotIos {}

/// Runs `app` in the app's one scene until the platform ends the process. It returns only on a platform other
/// than iOS, at once.
///
/// The app is started once the scene's scroll view is first laid out. Its frames are drawn on the graphics card in
/// the scroll view's layout pass that follows each request for one, and presented with the platform's own commit.
pub fn run<A: App + 'static>(app: A, options: IosOptions) -> NotIos {
    run_with_layers_drawn(app, options, FrameLayerDrawing::default())
}

/// Runs `app` as [`run`] does, with the renderer drawing its layer groups as `layer_drawing` says, for a build that
/// measures frame layers.
#[cfg(feature = "layer-switches")]
pub fn run_measuring_layers<A: App + 'static>(
    app: A,
    options: IosOptions,
    layer_drawing: FrameLayerDrawing,
) -> NotIos {
    run_with_layers_drawn(app, options, layer_drawing)
}

fn run_with_layers_drawn<A: App + 'static>(
    app: A,
    options: IosOptions,
    layer_drawing: FrameLayerDrawing,
) -> NotIos {
    #[cfg(target_os = "ios")]
    {
        application::run(Box::new(app), options, layer_drawing)
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (app, options, layer_drawing);
        NotIos
    }
}

#[cfg(target_os = "ios")]
pub use host_apple::data_folder;

/// The data folder of an app on iOS, which is `None` on every other platform.
#[cfg(not(target_os = "ios"))]
#[must_use]
pub const fn data_folder(_identifier: &str) -> Option<PathBuf> {
    None
}

/// Apple Color Emoji, sized as Core Text sizes it, or `None` when it is not there or on any platform other than iOS.
///
/// [`host_shared::emoji_font::ios_emoji_font_file`] finds it from this process's environment.
#[must_use]
pub fn emoji_font() -> Option<host_contract::EmojiFont> {
    let simulator_root = simulator_root();
    let file = host_shared::emoji_font::ios_emoji_font_file(simulator_root.as_deref());
    (cfg!(target_os = "ios") && file.is_file()).then_some(host_contract::EmojiFont {
        file,
        sizing: host_contract::EmojiFontSizing::CoreText,
    })
}

/// The files of San Francisco, the platform's own font, or `None` when they are not there or on any platform other
/// than iOS.
#[must_use]
pub fn system_font_files() -> Option<host_contract::SystemFontFiles> {
    cfg!(target_os = "ios")
        .then(|| {
            host_shared::system_font::ios_system_font_files(
                simulator_root().as_deref(),
                std::path::Path::is_file,
            )
        })
        .flatten()
}

fn simulator_root() -> Option<PathBuf> {
    std::env::var_os("SIMULATOR_ROOT").map(PathBuf::from)
}

/// The folder of the app's bundle, which holds the program and the files it was bundled with, or `None` when the
/// program's own path cannot be read.
#[cfg(target_os = "ios")]
#[must_use]
pub fn bundle_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(std::path::Path::to_path_buf))
}

/// The folder of an app's bundle on iOS, which is `None` on every other platform.
#[cfg(not(target_os = "ios"))]
#[must_use]
pub const fn bundle_folder() -> Option<PathBuf> {
    None
}
