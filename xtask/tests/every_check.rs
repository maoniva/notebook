use crate::fixture::{SMALL_PICTURE, small_workspace};

#[test]
fn check_with_no_names_runs_every_check_in_order() {
    let outcome = small_workspace("every_check")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&[]);

    assert_eq!(
        outcome.output,
        "layers-file: ok\nlayer-order: ok\nkit-crates: ok\nheavy-libraries: ok\nlayer-picture: ok\n\
         database-queries: ok\nplatform-checks: ok\nunsafe: ok\nsource-size: ok\nlint-markers: ok\n\
         comments: ok\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_check_name_that_does_not_exist_fails_listing_the_checks() {
    let outcome = small_workspace("unknown_check").check(&["layering"]);

    assert_eq!(
        outcome.output,
        "there is no check named layering; the checks are layers-file, layer-order, kit-crates, \
         heavy-libraries, layer-picture, database-queries, platform-checks, unsafe, source-size, \
         lint-markers, comments\n"
    );
    assert!(!outcome.succeeded);
}
