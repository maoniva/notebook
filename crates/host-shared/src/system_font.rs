use std::path::Path;

use host_contract::SystemFontFiles;

use crate::emoji_font::under_simulator_root;

const MACOS_UPRIGHT: &str = "/System/Library/Fonts/SFNS.ttf";
const MACOS_ITALIC: &str = "/System/Library/Fonts/SFNSItalic.ttf";
const IOS_UPRIGHT: &str = "/System/Library/Fonts/Core/SFUI.ttf";
const IOS_ITALIC: &str = "/System/Library/Fonts/Core/SFUIItalic.ttf";

/// San Francisco on macOS, or `None` unless `is_file` says both its files are there. Neither is opened.
#[must_use]
pub fn macos_system_font_files(is_file: impl Fn(&Path) -> bool) -> Option<SystemFontFiles> {
    both_there(
        SystemFontFiles {
            upright: MACOS_UPRIGHT.into(),
            italic: MACOS_ITALIC.into(),
        },
        is_file,
    )
}

/// San Francisco on iOS, or `None` unless `is_file` says both its files are there. Neither is opened.
///
/// They are under `simulator_root` when the app runs in the simulator, which names its root folder in the environment
/// variable `SIMULATOR_ROOT`.
#[must_use]
pub fn ios_system_font_files(
    simulator_root: Option<&Path>,
    is_file: impl Fn(&Path) -> bool,
) -> Option<SystemFontFiles> {
    both_there(
        SystemFontFiles {
            upright: under_simulator_root(simulator_root, Path::new(IOS_UPRIGHT)),
            italic: under_simulator_root(simulator_root, Path::new(IOS_ITALIC)),
        },
        is_file,
    )
}

fn both_there(files: SystemFontFiles, is_file: impl Fn(&Path) -> bool) -> Option<SystemFontFiles> {
    (is_file(&files.upright) && is_file(&files.italic)).then_some(files)
}
