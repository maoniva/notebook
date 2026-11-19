use std::path::Path;

use host_contract::{HostAbilities, HostState};
use notebook_app::NotebookApp;
use notebook_test_support::ScriptHost;

/// The host abilities of the macOS host, which scripts for macOS run under.
pub const HOST_ABILITIES: HostAbilities = host::macos::MACOS_ABILITIES;

/// Why the macOS host cannot be driven yet, so that every script is reported as not run on it.
pub const NO_DRIVEN_WINDOW: Option<&str> =
    Some("the macOS host offers no driven window yet (ticket #53)");

/// Gives the reason in [`NO_DRIVEN_WINDOW`], since there is no driven window to open.
pub fn open_driven_host(
    _app: NotebookApp,
    _state: HostState,
    _script: &Path,
    _output_folder: &Path,
) -> Result<Box<dyn ScriptHost>, String> {
    Err(NO_DRIVEN_WINDOW.unwrap_or_default().to_owned())
}
