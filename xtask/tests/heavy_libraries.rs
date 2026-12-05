use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn heavy_libraries_seen_only_by_their_adapters_pass() {
    let outcome = small_workspace("heavy_kept").check(&["heavy-libraries"]);

    assert_eq!(outcome.output, "heavy-libraries: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_heavy_library_outside_its_adapters_fails() {
    let outcome = small_workspace("heavy_outside")
        .dependency("notebook-view", "winit")
        .check(&["heavy-libraries"]);

    assert_eq!(
        outcome.output,
        "heavy-libraries | notebook-view -> winit | rule 3: notebook-view depends on winit; the \
         graphics libraries appear only in drawing-skia\n\
         heavy-libraries: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_heavy_library_reached_through_another_library_fails() {
    let outcome = small_workspace("heavy_through_library")
        .library("skia-bindings", &[])
        .library("shapes", &["skia-bindings"])
        .dependency("geometry", "shapes")
        .check(&["heavy-libraries"]);

    assert_eq!(
        outcome.output,
        "heavy-libraries | geometry -> skia-bindings | rule 3: geometry reaches skia-bindings through \
         geometry -> shapes -> skia-bindings; the graphics libraries appear only in drawing-skia\n\
         heavy-libraries: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_heavy_library_in_tests_outside_its_adapters_fails() {
    let outcome = small_workspace("heavy_in_tests")
        .dev_dependency("notebook-app", "winit")
        .check(&["heavy-libraries"]);

    assert!(
        outcome
            .output
            .starts_with("heavy-libraries | notebook-app -> winit | rule 3:")
    );
    assert!(!outcome.succeeded);
}
