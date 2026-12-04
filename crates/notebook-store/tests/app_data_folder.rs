use std::path::Path;

use notebook_store::{app_data_folder_prefixes, app_data_folders_holding};

#[test]
fn the_prefixes_are_the_first_word_of_each_line_of_the_shared_list_that_is_not_a_comment() {
    assert_eq!(
        app_data_folder_prefixes().collect::<Vec<_>>(),
        ["com.maoniva.", "com.avinoam."]
    );
}

#[test]
fn a_path_through_a_folder_with_any_prefix_names_that_folder() {
    let stand_in = Path::new(
        "/var/tmp/notebook-rust/tests/notebook-store/share/com.avinoam.notebook-rust/library.sqlite",
    );

    assert_eq!(
        app_data_folders_holding(stand_in),
        ["com.avinoam.notebook-rust"]
    );
}

#[test]
fn a_folder_whose_name_holds_a_prefix_anywhere_in_any_case_is_named() {
    for (stand_in, name) in [
        (
            "/var/tmp/notebook-rust/tests/notebook-store/Group Containers/TEAM123.com.avinoam.standin/library.sqlite",
            "TEAM123.com.avinoam.standin",
        ),
        (
            "/var/tmp/notebook-rust/tests/notebook-store/backup-com.maoniva.notebook/library.sqlite",
            "backup-com.maoniva.notebook",
        ),
        (
            "/var/tmp/notebook-rust/tests/notebook-store/COM.MAONIVA.NOTEBOOK/library.sqlite",
            "COM.MAONIVA.NOTEBOOK",
        ),
    ] {
        assert_eq!(app_data_folders_holding(Path::new(stand_in)), [name]);
    }
    let other = Path::new(
        "/var/tmp/notebook-rust/tests/notebook-store/com-maoniva-notebook/library.sqlite",
    );
    assert_eq!(app_data_folders_holding(other), Vec::<String>::new());
}

#[test]
fn a_link_behind_a_parent_folder_after_a_missing_folder_is_followed() {
    let folder = Path::new("/var/tmp/notebook-rust/tests/notebook-store")
        .join(format!("parent-folder-{}", std::process::id()));
    let _gone = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("com.maoniva.standin")).expect("a stand-in folder");
    std::fs::create_dir_all(folder.join("scratch")).expect("a scratch folder");
    std::os::unix::fs::symlink(
        folder.join("com.maoniva.standin"),
        folder.join("scratch/link"),
    )
    .expect("a link");

    let named = app_data_folders_holding(&folder.join("scratch/missing/../link/library.sqlite"));

    assert_eq!(named, ["com.maoniva.standin"]);
    std::fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
