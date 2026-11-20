use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

fn layers_with_unsafe_folders(folders: &str) -> String {
    format!("unsafe-folders = [{folders}]\n{SMALL_LAYERS}")
}

#[test]
fn unsafe_outside_the_listed_folders_fails_naming_the_file_and_line() {
    let outcome = small_workspace("unsafe_outside")
        .layers(&layers_with_unsafe_folders(
            "\"crates/drawing-vello/src/surface\"",
        ))
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn word() -> &'static str {\n    \"unsafe\"\n}\n\npub unsafe fn raw() {}\n",
        )
        .file(
            "crates/drawing-vello/src/surface/mod.rs",
            "pub unsafe fn present() {}\n",
        )
        .check(&["unsafe"]);

    assert_eq!(
        outcome.output,
        "unsafe | crates/notebook-view/src/lib.rs | rule 6: crates/notebook-view/src/lib.rs:5 uses \
         unsafe; it appears only in the folders that layers.toml lists under unsafe-folders\n\
         unsafe: 1 failure\n"
            .to_owned() + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn unsafe_in_a_listed_folder_passes() {
    let outcome = small_workspace("unsafe_inside")
        .layers(&layers_with_unsafe_folders(
            "\"crates/drawing-vello/src/surface\"",
        ))
        .file(
            "crates/drawing-vello/src/surface/mod.rs",
            "pub fn present() {\n    unsafe { std::hint::unreachable_unchecked() }\n}\n",
        )
        .check(&["unsafe"]);

    assert_eq!(outcome.output, "unsafe: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_listed_folder_that_does_not_exist_fails() {
    let outcome = small_workspace("unsafe_folder_missing")
        .layers(&layers_with_unsafe_folders("\"crates/host/src/apple\""))
        .check(&["unsafe"]);

    assert_eq!(
        outcome.output,
        "unsafe | crates/host/src/apple | rule 6: layers.toml lists crates/host/src/apple under \
         unsafe-folders, and there is no such folder\n\
         unsafe: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}
