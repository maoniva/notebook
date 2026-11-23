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
    let first = folder.path().join("first.sqlite");
    let second = folder.path().join("second.sqlite");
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
        "usage: generate-library <small|large|notebooks> [--path <file> | --if-missing] | --text <text-file>... --path <file>\n"
    );
}

#[test]
fn the_program_refuses_an_apps_data_folder() {
    let test_folder = new_test_folder();
    let path = test_folder
        .path()
        .join("com.avinoam.notebook-rust/library.sqlite");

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
    let stand_in_data_folder = folder.path().join("share/com.avinoam.notebook2");
    std::fs::create_dir_all(&stand_in_data_folder).unwrap();
    std::fs::write(stand_in_data_folder.join("library.sqlite"), b"real notes").unwrap();
    std::os::unix::fs::symlink(&stand_in_data_folder, folder.path().join("x")).unwrap();
    let path = folder.path().join("x/library.sqlite");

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

#[test]
fn a_text_file_gives_one_note_with_a_body_block_for_each_line() {
    let content =
        notebook_test_support::notes_of_lines(&["First line\n\nThird, after an empty one\n"]);

    let texts: Vec<&str> = content
        .blocks
        .iter()
        .map(|note_block| note_block.block.text())
        .collect();
    assert_eq!(texts, ["First line", "", "Third, after an empty one"]);
    assert_eq!((content.notebooks.len(), content.notes.len()), (1, 1));
    assert!(
        content
            .blocks
            .iter()
            .all(|note_block| note_block.block.kind() == notebook_model::Kind::Body)
    );
}

#[test]
fn each_text_file_gives_a_note_of_its_own_in_the_order_given() {
    let content = notebook_test_support::notes_of_lines(&["One\nTwo\n", "Three\n"]);

    let notes_and_texts: Vec<(usize, &str)> = content
        .blocks
        .iter()
        .map(|note_block| {
            let note = content
                .notes
                .iter()
                .position(|note| note.id == note_block.note)
                .expect("the block's note is in the save");
            (note, note_block.block.text())
        })
        .collect();
    assert_eq!(notes_and_texts, [(0, "One"), (0, "Two"), (1, "Three")]);
    assert!(content.notes[0].created < content.notes[1].created);
}

#[test]
fn the_program_makes_a_library_of_two_notes_from_two_text_files() {
    let folder = new_test_folder();
    let first = folder.path().join("first.txt");
    let second = folder.path().join("second.txt");
    std::fs::write(&first, "One\n").expect("the text file is written");
    std::fs::write(&second, "Two\n").expect("the text file is written");
    let library = folder.path().join("from-texts.sqlite");

    let output = generate_library(&[
        "--text",
        first.to_str().expect("a UTF-8 path"),
        "--text",
        second.to_str().expect("a UTF-8 path"),
        "--path",
        library.to_str().expect("a UTF-8 path"),
    ]);

    assert!(
        output.status.success(),
        "generate-library failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let from_one = folder.path().join("from-one.sqlite");
    generate_library(&[
        "--text",
        first.to_str().expect("a UTF-8 path"),
        "--path",
        from_one.to_str().expect("a UTF-8 path"),
    ]);
    assert!(
        std::fs::read(&library).expect("the library is written")
            != std::fs::read(&from_one).expect("the library of one note is written"),
        "the second text file made no difference"
    );
}

#[test]
fn the_program_makes_a_library_from_a_text_file() {
    let folder = new_test_folder();
    let text = folder.path().join("note.txt");
    std::fs::write(&text, "One\nTwo\n").expect("the text file is written");
    let library = folder.path().join("from-text.sqlite");

    let output = generate_library(&[
        "--text",
        text.to_str().expect("a UTF-8 path"),
        "--path",
        library.to_str().expect("a UTF-8 path"),
    ]);

    assert!(
        output.status.success(),
        "generate-library failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        std::fs::metadata(&library)
            .expect("the library is written")
            .len()
            > 4096
    );
}
