use std::path::Path;
use std::process::{Command, Output};

use crate::support::new_test_folder;

fn generate_library(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_generate-library"))
        .args(arguments)
        .output()
        .expect("generate-library runs")
}

fn generate_into(recipe: &str, path: &Path) {
    let output = generate_library(&[recipe, "--path", path.to_str().expect("a UTF-8 path")]);
    assert!(
        output.status.success(),
        "generate-library failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_same_recipe_twice_gives_identical_library_files() {
    let folder = new_test_folder();
    let first = folder.join("first.sqlite");
    let second = folder.join("second.sqlite");
    generate_into("small", &first);
    generate_into("small", &second);
    generate_into("small", &second);

    let first_bytes = std::fs::read(&first).expect("the first library is written");
    let second_bytes = std::fs::read(&second).expect("the second library is written");
    assert!(first_bytes.len() > 4096);
    assert!(first_bytes == second_bytes, "the two library files differ");
}

#[test]
fn an_unknown_recipe_is_refused_with_the_usage() {
    let output = generate_library(&["medium"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "usage: generate-library <small|large> [--path <file> | --if-missing]\n"
    );
}

#[test]
fn the_program_refuses_an_apps_data_folder() {
    let path = new_test_folder().join("com.avinoam.notebook-rust/library.sqlite");

    let output = generate_library(&["small", "--path", path.to_str().expect("a UTF-8 path")]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "generate-library: {} is inside an app's data folder, where a generated library is never written\n",
            path.display()
        )
    );
}

#[test]
fn the_program_refuses_a_path_that_reaches_an_apps_data_folder_through_a_link() {
    let folder = new_test_folder();
    let stand_in_data_folder = folder.join("share/com.avinoam.notebook2");
    std::fs::create_dir_all(&stand_in_data_folder).unwrap();
    std::fs::write(stand_in_data_folder.join("library.sqlite"), b"real notes").unwrap();
    std::os::unix::fs::symlink(&stand_in_data_folder, folder.join("x")).unwrap();
    let path = folder.join("x/library.sqlite");

    let output = generate_library(&["small", "--path", path.to_str().expect("a UTF-8 path")]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "generate-library: {} is inside an app's data folder, where a generated library is never written\n",
            path.display()
        )
    );
    assert_eq!(
        std::fs::read(stand_in_data_folder.join("library.sqlite")).unwrap(),
        b"real notes"
    );
}
