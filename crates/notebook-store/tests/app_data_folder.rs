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
