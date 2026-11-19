use std::path::PathBuf;

use host::data_folder::{DataFolderEnvironment, apple_data_folder, linux_data_folder};

const STAND_IN_HOME: &str = "/var/tmp/notebook-rust/tests/host/home";

fn environment(home: Option<&str>, xdg_data_home: Option<&str>) -> DataFolderEnvironment {
    DataFolderEnvironment {
        home: home.map(PathBuf::from),
        xdg_data_home: xdg_data_home.map(PathBuf::from),
    }
}

#[test]
fn the_linux_data_folder_is_named_after_the_app_in_xdg_data_home() {
    let environment = environment(
        Some(STAND_IN_HOME),
        Some("/var/tmp/notebook-rust/tests/host/data"),
    );

    assert_eq!(
        linux_data_folder("com.example.app", &environment),
        Some(PathBuf::from(
            "/var/tmp/notebook-rust/tests/host/data/com.example.app"
        ))
    );
}

#[test]
fn the_linux_data_folder_is_under_local_share_when_xdg_data_home_is_not_absolute() {
    for xdg_data_home in [None, Some("relative/data")] {
        let environment = environment(Some(STAND_IN_HOME), xdg_data_home);

        assert_eq!(
            linux_data_folder("com.example.app", &environment),
            Some(PathBuf::from(
                "/var/tmp/notebook-rust/tests/host/home/.local/share/com.example.app"
            ))
        );
    }
}

#[test]
fn there_is_no_linux_data_folder_without_an_absolute_home_or_data_home() {
    for home in [None, Some("relative/home")] {
        assert_eq!(
            linux_data_folder("com.example.app", &environment(home, None)),
            None
        );
    }
}

#[test]
fn the_macos_data_folder_is_named_after_the_app_in_application_support() {
    let environment = environment(
        Some(STAND_IN_HOME),
        Some("/var/tmp/notebook-rust/tests/host/data"),
    );

    assert_eq!(
        apple_data_folder("com.example.app", &environment),
        Some(PathBuf::from(
            "/var/tmp/notebook-rust/tests/host/home/Library/Application Support/com.example.app"
        ))
    );
}

#[test]
fn the_ios_data_folder_is_inside_the_app_s_container() {
    let container = "/var/tmp/notebook-rust/tests/host/Containers/Data/Application/0A1B2C3D";

    assert_eq!(
        apple_data_folder("com.example.app", &environment(Some(container), None)),
        Some(PathBuf::from(
            "/var/tmp/notebook-rust/tests/host/Containers/Data/Application/0A1B2C3D/Library/Application Support/com.example.app"
        ))
    );
}

#[test]
fn there_is_no_apple_data_folder_without_an_absolute_home() {
    for home in [None, Some("relative/home")] {
        assert_eq!(
            apple_data_folder("com.example.app", &environment(home, None)),
            None
        );
    }
}
