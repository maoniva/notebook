use std::path::Path;

use notebook_app::{LibraryFileRefused, prepare_library_file};

use crate::support::new_test_folder;

#[test]
fn with_no_file_named_the_library_is_in_the_app_s_data_folder_which_is_made() {
    let data_folder = new_test_folder().join("share/com.avinoam.notebook-rust");

    let file = prepare_library_file(Some(&data_folder), None);

    assert_eq!(file, Ok(data_folder.join("library.sqlite")));
    assert!(data_folder.is_dir());
}

#[test]
fn a_named_file_is_the_library_and_its_folder_is_made() {
    let named = new_test_folder().join("libraries/large.sqlite");

    let file = prepare_library_file(None, Some(&named));

    assert_eq!(file, Ok(named.clone()));
    assert!(named.parent().unwrap().is_dir());
}

#[test]
fn a_file_in_the_folder_of_either_old_app_is_refused_and_nothing_is_made() {
    for old_folder in ["com.avinoam.notebook", "com.avinoam.notebook2"] {
        let share = new_test_folder().join("share");
        let named = share.join(old_folder).join("library.sqlite");

        let file = prepare_library_file(None, Some(&named));

        assert_eq!(
            file,
            Err(LibraryFileRefused::InAnotherAppsDataFolder(named))
        );
        assert!(!share.exists());
    }
}

#[test]
fn a_data_folder_of_another_app_is_refused() {
    let data_folder = new_test_folder().join("share/com.avinoam.notebook");

    let file = prepare_library_file(Some(&data_folder), None);

    assert_eq!(
        file,
        Err(LibraryFileRefused::InAnotherAppsDataFolder(
            data_folder.join("library.sqlite")
        ))
    );
    assert!(!data_folder.exists());
}

#[test]
fn a_file_reached_through_a_link_into_an_old_app_s_folder_is_refused() {
    let share = new_test_folder().join("share");
    std::fs::create_dir_all(share.join("com.avinoam.notebook")).unwrap();
    std::os::unix::fs::symlink(Path::new("com.avinoam.notebook"), share.join("notes")).unwrap();
    let named = share.join("notes/inner/library.sqlite");

    let file = prepare_library_file(None, Some(&named));

    assert_eq!(
        file,
        Err(LibraryFileRefused::InAnotherAppsDataFolder(named))
    );
    assert!(!share.join("com.avinoam.notebook/inner").exists());
}

#[test]
fn with_no_data_folder_and_no_file_named_there_is_no_library() {
    assert_eq!(
        prepare_library_file(None, None),
        Err(LibraryFileRefused::NoDataFolder)
    );
}
