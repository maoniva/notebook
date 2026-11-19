use std::path::PathBuf;

use host::desktop::data_folder;

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("the tests run with a home folder"))
}

#[cfg(target_os = "linux")]
#[test]
fn the_linux_data_folder_is_named_after_the_app_in_the_data_home() {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"));

    assert_eq!(
        data_folder("com.example.app"),
        Some(data_home.join("com.example.app"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_macos_data_folder_is_named_after_the_app_in_application_support() {
    assert_eq!(
        data_folder("com.example.app"),
        Some(home().join("Library/Application Support/com.example.app"))
    );
}
