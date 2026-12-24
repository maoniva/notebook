use std::path::{Path, PathBuf};

/// Noto Color Emoji where Linux distributions install it, in the order they are tried: Debian and Ubuntu, then Arch.
pub const LINUX_EMOJI_FONT_FILES: [&str; 2] = [
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/noto/NotoColorEmoji.ttf",
];

/// Apple Color Emoji on macOS.
pub const MACOS_EMOJI_FONT_FILE: &str = "/System/Library/Fonts/Apple Color Emoji.ttc";

/// Apple Color Emoji on iOS, under the simulator's root folder in the simulator.
pub const IOS_EMOJI_FONT_FILE: &str =
    "/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc";

/// The first of [`LINUX_EMOJI_FONT_FILES`] that `is_file` says is there, or `None` when none is.
#[must_use]
pub fn linux_emoji_font_file(is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    LINUX_EMOJI_FONT_FILES
        .iter()
        .map(Path::new)
        .find(|path| is_file(path))
        .map(Path::to_path_buf)
}

/// Apple Color Emoji on iOS: [`IOS_EMOJI_FONT_FILE`], under `simulator_root` when the app runs in the simulator,
/// which names its root folder in the environment variable `SIMULATOR_ROOT`.
#[must_use]
pub fn ios_emoji_font_file(simulator_root: Option<&Path>) -> PathBuf {
    under_simulator_root(simulator_root, Path::new(IOS_EMOJI_FONT_FILE))
}

pub(crate) fn under_simulator_root(simulator_root: Option<&Path>, file: &Path) -> PathBuf {
    simulator_root.map_or_else(
        || file.to_path_buf(),
        |root| root.join(file.strip_prefix("/").unwrap_or(file)),
    )
}
