use notebook_test_support::{Recipe, make_generated_library, time_notebook_switching};

use crate::support::new_test_folder;

#[test]
fn switching_notebooks_goes_back_and_forth_between_the_two_notebooks_and_writes_the_notes_of_each()
{
    let test_folder = new_test_folder();
    let path = test_folder.path().join("notebooks.sqlite");
    make_generated_library(&Recipe::NOTEBOOKS, &path).expect("the library of notebooks is made");
    let mut out = Vec::new();

    time_notebook_switching(path, &mut out).expect("the switches are timed");

    let written = String::from_utf8(out).expect("the times are words");
    let notes_switched_into: Vec<&str> = written
        .lines()
        .map(|line| {
            line.split_whitespace()
                .find(|pair| pair.starts_with("notes="))
                .unwrap_or(line)
        })
        .collect();
    assert_eq!(notes_switched_into, ["notes=4", "notes=3"].repeat(20));
}
