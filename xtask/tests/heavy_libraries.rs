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
        .dependency("notebook-view", "wgpu")
        .check(&["heavy-libraries"]);

    assert_eq!(
        outcome.output,
        "heavy-libraries | notebook-view -> wgpu | rule 3: notebook-view depends on wgpu; the \
         graphics libraries appear only in drawing-vello\n\
         heavy-libraries: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_heavy_library_reached_through_another_library_fails() {
    let outcome = small_workspace("heavy_through_library")
        .library("vello_cpu", &[])
        .library("shapes", &["vello_cpu"])
        .dependency("geometry", "shapes")
        .check(&["heavy-libraries"]);

    assert_eq!(
        outcome.output,
        "heavy-libraries | geometry -> vello_cpu | rule 3: geometry reaches vello_cpu through \
         geometry -> shapes -> vello_cpu; the graphics libraries appear only in drawing-vello\n\
         heavy-libraries: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_heavy_library_in_tests_outside_its_adapters_fails() {
    let outcome = small_workspace("heavy_in_tests")
        .dev_dependency("notebook-app", "wgpu")
        .check(&["heavy-libraries"]);

    assert!(
        outcome
            .output
            .starts_with("heavy-libraries | notebook-app -> wgpu | rule 3:")
    );
    assert!(!outcome.succeeded);
}
