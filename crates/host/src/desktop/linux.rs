use std::path::PathBuf;
use std::time::Duration;

use winit::error::EventLoopError;
use winit::event_loop::EventLoop;

use host_contract::{
    Appearance, HostAbilities, KeyConventions, PointerKind, Preferences, Scrolling,
};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::AppMomentum,
    key_conventions: KeyConventions::ControlKey,
};

pub const fn preferences(appearance: Appearance) -> Preferences {
    Preferences {
        appearance,
        double_click_interval: Duration::from_millis(500),
        caret_blink_interval: Some(Duration::from_millis(500)),
        reduce_motion: false,
    }
}

/// The data folder of the app named `identifier`, such as `com.example.app`: the folder of that name under
/// `$XDG_DATA_HOME`, or under `~/.local/share` when `XDG_DATA_HOME` is not set to an absolute path.
///
/// Gives `None` when neither `XDG_DATA_HOME` nor `HOME` is an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let data_home = absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local").join("share")))?;
    Some(data_home.join(identifier))
}

/// The event loop.
pub fn event_loop() -> Result<EventLoop, EventLoopError> {
    EventLoop::new()
}
