use std::path::PathBuf;

use winit::error::EventLoopError;
use winit::event_loop::EventLoop;

use crate::data_folder::{DataFolderEnvironment, linux_cache_folder, linux_data_folder};
use host_contract::{EditMenu, Haptics, HostAbilities, KeyConventions, PointerKind, Scrolling};

pub const ABILITIES: HostAbilities = HostAbilities {
    primary_pointer: PointerKind::Mouse,
    draws_caret: false,
    draws_selection: false,
    handles_selection_gestures: false,
    scrolling: Scrolling::AppMomentum,
    key_conventions: KeyConventions::ControlKey,
    haptics: Haptics::NotPlayed,
    edit_menu: EditMenu::None,
    paste_control: host_contract::PasteControl::Drawn,
};

/// The data folder of the app named `identifier`, such as `com.example.app`, as [`linux_data_folder`] finds it in
/// this process's environment.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    linux_data_folder(identifier, &DataFolderEnvironment::of_process())
}

/// The cache folder of the app named `identifier`, as [`linux_cache_folder`] finds it in this process's environment.
#[must_use]
pub fn cache_folder(identifier: &str) -> Option<PathBuf> {
    linux_cache_folder(identifier, &DataFolderEnvironment::of_process())
}

/// The event loop.
pub fn event_loop() -> Result<EventLoop, EventLoopError> {
    EventLoop::new()
}
