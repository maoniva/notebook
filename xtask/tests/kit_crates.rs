use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn kit_crates_that_know_no_notebook_crate_pass() {
    let outcome = small_workspace("kit_kept").check(&["kit-crates"]);

    assert_eq!(outcome.output, "kit-crates: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_kit_crate_depending_on_a_notebook_crate_fails() {
    let outcome = small_workspace("kit_on_notebook")
        .dependency("drawing", "notebook-model")
        .check(&["kit-crates"]);

    assert_eq!(
        outcome.output,
        "kit-crates | drawing -> notebook-model | rule 2: drawing is a kit crate and depends on \
         notebook-model; a kit crate never depends on a notebook- crate\n\
         kit-crates: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_kit_crate_whose_tests_use_a_notebook_crate_fails() {
    let outcome = small_workspace("kit_tests_on_notebook")
        .dev_dependency("drawing-vello", "notebook-model")
        .check(&["kit-crates"]);

    assert!(
        outcome
            .output
            .starts_with("kit-crates | drawing-vello -> notebook-model | rule 2:")
    );
    assert!(!outcome.succeeded);
}
