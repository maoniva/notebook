use std::ffi::OsString;
use std::path::{Path, PathBuf};

use notebook_app::{APP_IDENTIFIER, LibraryFileRefused, named_library_file, prepare_library_file};

use crate::support::new_test_folder;

#[test]
fn the_app_s_identifier_which_names_its_data_folder_is_maoniva_s_notebook() {
    assert_eq!(APP_IDENTIFIER, "com.maoniva.notebook");
}

#[test]
fn with_no_file_named_the_library_is_in_the_app_s_data_folder_which_is_made() {
    let test_folder = new_test_folder();
    let data_folder = test_folder.path().join("share/com.maoniva.notebook");

    let file = prepare_library_file(Some(&data_folder), None);

    assert_eq!(file, Ok(data_folder.join("library.sqlite")));
    assert!(data_folder.is_dir());
}

#[test]
fn a_named_file_is_the_library_and_its_folder_is_made() {
    let test_folder = new_test_folder();
    let named = test_folder.path().join("libraries/large.sqlite");

    let file = prepare_library_file(None, Some(&named));

    assert_eq!(file, Ok(named.clone()));
    assert!(named.parent().unwrap().is_dir());
}

#[test]
fn a_file_in_the_folder_of_an_old_app_or_another_app_is_refused_and_nothing_is_made() {
    for old_folder in [
        "com.avinoam.notebook",
        "com.avinoam.notebook2",
        "com.avinoam.notebook-rust",
        "com.maoniva.another-app",
    ] {
        let test_folder = new_test_folder();
        let share = test_folder.path().join("share");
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
    let test_folder = new_test_folder();
    let data_folder = test_folder.path().join("share/com.avinoam.notebook");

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
    let test_folder = new_test_folder();
    let share = test_folder.path().join("share");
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

#[test]
fn a_program_s_arguments_name_no_library_file_or_one() {
    assert_eq!(
        named_library_file(["/opt/notebook-desktop"].map(OsString::from)),
        Ok(None)
    );
    assert_eq!(
        named_library_file(["/opt/notebook-desktop", "large.sqlite"].map(OsString::from)),
        Ok(Some(PathBuf::from("large.sqlite")))
    );
}

#[test]
fn arguments_that_name_two_library_files_are_refused_with_the_usage() {
    let refusal =
        named_library_file(["/opt/notebook-desktop", "a.sqlite", "b.sqlite"].map(OsString::from));

    assert_eq!(
        refusal,
        Err(LibraryFileRefused::MoreThanOneNamed {
            program: "notebook-desktop".to_owned()
        })
    );
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "usage: notebook-desktop [library-file]"
    );
}

#[test]
fn an_unknown_option_is_refused_with_the_usage_and_never_taken_for_a_file() {
    let refusal = named_library_file(["/opt/notebook-desktop", "--help"].map(OsString::from));

    assert_eq!(
        refusal,
        Err(LibraryFileRefused::UnknownOption {
            program: "notebook-desktop".to_owned(),
            option: "--help".to_owned(),
        })
    );
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "unknown option --help; usage: notebook-desktop [library-file]"
    );
}
