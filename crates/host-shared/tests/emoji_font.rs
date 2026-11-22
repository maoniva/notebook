use std::path::{Path, PathBuf};

use host_shared::emoji_font::{ios_emoji_font_file, linux_emoji_font_file};

#[test]
fn linux_takes_the_first_noto_color_emoji_that_is_there() {
    assert_eq!(
        linux_emoji_font_file(|_| true),
        Some(PathBuf::from(
            "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf"
        ))
    );
    assert_eq!(
        linux_emoji_font_file(|path| path.starts_with("/usr/share/fonts/noto")),
        Some(PathBuf::from("/usr/share/fonts/noto/NotoColorEmoji.ttf"))
    );
}

#[test]
fn linux_has_no_emoji_font_when_none_is_there() {
    assert_eq!(linux_emoji_font_file(|_| false), None);
}

#[test]
fn ios_finds_apple_color_emoji_in_the_system_or_under_the_simulator_root() {
    assert_eq!(
        ios_emoji_font_file(None),
        PathBuf::from("/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc")
    );
    assert_eq!(
        ios_emoji_font_file(Some(Path::new(
            "/var/tmp/notebook-rust/tests/host/RuntimeRoot"
        ))),
        PathBuf::from(
            "/var/tmp/notebook-rust/tests/host/RuntimeRoot/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc"
        )
    );
}
