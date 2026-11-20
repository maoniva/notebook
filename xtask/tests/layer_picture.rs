use crate::fixture::{ALLOW_HINT, SMALL_PICTURE, small_workspace};

#[test]
fn a_picture_that_matches_the_file_passes() {
    let outcome = small_workspace("picture_kept")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&["layer-picture"]);

    assert_eq!(outcome.output, "layer-picture: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_picture_with_a_crate_in_another_layer_fails() {
    let outcome = small_workspace("picture_moved")
        .file(
            "docs/architecture.md",
            &SMALL_PICTURE.replace("2  notebook-app", "2  notebook-app  notebook-view"),
        )
        .check(&["layer-picture"]);

    assert_eq!(
        outcome.output,
        "layer-picture | docs/architecture.md | rule 1: the layer picture does not match \
         layers.toml; with spaces aligned as you like, it should read:\n\
         3  notebook-desktop  xtask\n\
         2  notebook-app\n\
         1  drawing  notebook-view\n\
         0  geometry  notebook-model\n\
         \n\
         adapters, used only by layer 3 and by tests:\n   drawing-vello\n\
         \n\
         used only by tests and tools:\n   notebook-test-support\n\
         layer-picture: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
