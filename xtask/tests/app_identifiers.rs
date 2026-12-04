use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str =
    "  not checked: names put together at run time or by a macro from pieces\n";
const APP_IDENTIFIER: &str = "writes an app identifier in a kit crate; a kit crate holds no Notebook names, so it \
                              takes the identifier from the program or names com.example.app";
const NOTEBOOK_NAME: &str = "writes a name starting Notebook in a kit crate; a kit crate holds no Notebook names, \
                             so it takes the name from the program";

#[test]
fn an_app_identifier_in_a_kit_crate_or_its_tests_fails_naming_the_file_and_line() {
    let outcome = small_workspace("app_identifier_in_kit")
        .file(
            "crates/drawing/src/lib.rs",
            "pub const STORE: &str = \"org.example.notebook.library-key\";\n",
        )
        .file(
            "crates/drawing-vello/tests/main.rs",
            "const OLD: &str = \"/home/a/.local/share/net.old.notebook\";\n",
        )
        .check(&["app-identifiers"]);

    assert_eq!(
        outcome.output,
        format!(
            "app-identifiers | crates/drawing-vello/tests/main.rs | rule 17: crates/drawing-vello/tests/main.rs:1 \
             {APP_IDENTIFIER}\n\
             app-identifiers | crates/drawing/src/lib.rs | rule 17: crates/drawing/src/lib.rs:1 {APP_IDENTIFIER}\n\
             app-identifiers: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_name_starting_notebook_in_a_kit_crate_fails() {
    let outcome = small_workspace("notebook_name_in_kit")
        .file(
            "crates/geometry/src/lib.rs",
            "pub struct NotebookView;\n\npub const CLASS: &str = \"NotebookWindow\";\n\
             pub const AGENT: &str = \"NotebookRust/1.0\";\npub const LIST: &str = \"NotebooksList\";\n",
        )
        .check(&["app-identifiers"]);

    assert_eq!(
        outcome.output,
        format!(
            "app-identifiers | crates/geometry/src/lib.rs | rule 17: crates/geometry/src/lib.rs:1 {NOTEBOOK_NAME}\n\
             app-identifiers | crates/geometry/src/lib.rs | rule 17: crates/geometry/src/lib.rs:3 {NOTEBOOK_NAME}\n\
             app-identifiers | crates/geometry/src/lib.rs | rule 17: crates/geometry/src/lib.rs:4 {NOTEBOOK_NAME}\n\
             app-identifiers | crates/geometry/src/lib.rs | rule 17: crates/geometry/src/lib.rs:5 {NOTEBOOK_NAME}\n\
             app-identifiers: 4 failures\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn app_names_outside_kit_crates_in_comments_or_in_plain_words_pass() {
    let outcome = small_workspace("app_identifier_kept")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub const APP_IDENTIFIER: &str = \"com.maoniva.notebook\";\npub struct NotebookApp;\n",
        )
        .file(
            "crates/drawing/src/lib.rs",
            "/// Draws for an app such as `com.maoniva.notebook`, or `NotebookApp`.\n\
             pub const SAMPLE: &str = \"Notebook keeps every note in one scroll, com.example.app\";\n\
             pub const TITLE: &str = \"Notebooks\";\npub const HEADING: &str = \"All Notebooks: 3\";\n",
        )
        .check(&["app-identifiers"]);

    assert_eq!(
        outcome.output,
        format!("app-identifiers: ok\n{NOT_CHECKED}")
    );
    assert!(outcome.succeeded);
}
