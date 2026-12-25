use std::path::{Path, PathBuf};

use host_contract::SystemFontFiles;
use host_shared::system_font::{ios_system_font_files, macos_system_font_files};

#[test]
fn macos_names_san_francisco_upright_and_italic() {
    assert_eq!(
        macos_system_font_files(|_| true),
        Some(SystemFontFiles {
            upright: PathBuf::from("/System/Library/Fonts/SFNS.ttf"),
            italic: PathBuf::from("/System/Library/Fonts/SFNSItalic.ttf"),
        })
    );
}

#[test]
fn ios_names_san_francisco_in_the_system_or_under_the_simulator_root() {
    assert_eq!(
        ios_system_font_files(None, |_| true),
        Some(SystemFontFiles {
            upright: PathBuf::from("/System/Library/Fonts/Core/SFUI.ttf"),
            italic: PathBuf::from("/System/Library/Fonts/Core/SFUIItalic.ttf"),
        })
    );
    let simulator_root = Path::new("/var/tmp/notebook-rust/tests/host/RuntimeRoot");
    assert_eq!(
        ios_system_font_files(Some(simulator_root), |path| path
            .starts_with(simulator_root)),
        Some(SystemFontFiles {
            upright: PathBuf::from(
                "/var/tmp/notebook-rust/tests/host/RuntimeRoot/System/Library/Fonts/Core/SFUI.ttf"
            ),
            italic: PathBuf::from(
                "/var/tmp/notebook-rust/tests/host/RuntimeRoot/System/Library/Fonts/Core/SFUIItalic.ttf"
            ),
        })
    );
}

#[test]
fn a_system_without_both_files_names_none() {
    let upright_alone = |path: &Path| !path.to_string_lossy().contains("Italic");

    assert_eq!(macos_system_font_files(upright_alone), None);
    assert_eq!(ios_system_font_files(None, upright_alone), None);
}
