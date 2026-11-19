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
