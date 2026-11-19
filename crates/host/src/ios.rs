#[cfg(target_os = "ios")]
mod application;
#[cfg(target_os = "ios")]
mod presenting;
#[cfg(target_os = "ios")]
mod scroll_view;
mod scroller_host;

#[cfg(not(target_os = "ios"))]
use std::path::PathBuf;
use std::time::Instant;

use host_contract::App;

pub use scroller_host::{IOS_ABILITIES, ScrollerChange, ScrollerHost, ViewSize};

/// How [`run`] starts the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IosOptions {
    /// When given, the moment the program started. A line then goes to standard error for that moment, for the
    /// moment [`run`] is called, when the platform has launched the app and made its view, and for each frame
    /// presented, with the time since the program started, the wall clock and how long each frame took, for
    /// measuring.
    pub frame_log: Option<Instant>,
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
/// The app is started once the scene's scroll view is first laid out. Its frames are drawn on the processor in
/// the scroll view's layout pass that follows each request for one, in step with the platform's own commit.
pub fn run<A: App + 'static>(app: A, options: IosOptions) -> NotIos {
    #[cfg(target_os = "ios")]
    {
        application::run(Box::new(app), options)
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (app, options);
        NotIos
    }
}

#[cfg(target_os = "ios")]
pub use crate::apple::data_folder;

/// The data folder of an app on iOS, which is `None` on every other platform.
#[cfg(not(target_os = "ios"))]
#[must_use]
pub const fn data_folder(_identifier: &str) -> Option<PathBuf> {
    None
}
