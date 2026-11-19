use std::path::PathBuf;
use std::time::Duration;

use host_contract::{
    Appearance, HostAbilities, KeyConventions, PointerKind, Preferences, Scrolling,
};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::HostMomentum,
    key_conventions: KeyConventions::CommandKey,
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
/// `~/Library/Application Support`.
///
/// Gives `None` when `HOME` is not an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())?;
    Some(
        home.join("Library")
            .join("Application Support")
            .join(identifier),
    )
}
