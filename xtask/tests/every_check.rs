use crate::fixture::{SMALL_PICTURE, small_workspace};

#[test]
fn check_with_no_names_runs_every_check_in_order() {
    let outcome = small_workspace("every_check")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&[]);

    assert_eq!(
        outcome.output,
        "layers-file: ok\nlayer-order: ok\nkit-crates: ok\nheavy-libraries: ok\nlayer-picture: ok\n\
         database-queries: ok\n  not checked: queries built from pieces at run time or written in a macro \
         (docs/not-yet.md)\nplatform-checks: ok\n  not checked: platform checks made at run time other than \
         std::env::consts (docs/not-yet.md)\nunsafe: ok\nplatforms: ok\n  \
         not checked: linking a program, the targets x86_64-apple-darwin and aarch64-apple-ios-sim, the \
         programs, the tools and the test-only crates but the platform crates, Objective-C method names in \
         defined classes, which system versions have an API, and running (docs/research/apple-check-from-linux.md)\n\
         source-size: ok\nlint-markers: ok\n  not checked: the lints tables of each Cargo.toml \
         (docs/not-yet.md)\ncomments: ok\nscroller-requests: ok\nsync-engine: ok\n\
         protected-data-folders: ok\n  not checked: a folder's name built from pieces at run time, a name of the \
         app identifier's start written with no / beside it (an argument to Path::join), a # inside a string of a \
         shell or Python file, which is taken for a comment, whether a script passes each path it handles to the \
         guard, and scripts outside tools/ or not ending in .sh or .py\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_check_name_that_does_not_exist_fails_listing_the_checks() {
    let outcome = small_workspace("unknown_check").check(&["layering"]);

    assert_eq!(
        outcome.output,
        "there is no check named layering; the checks are layers-file, layer-order, kit-crates, \
         heavy-libraries, layer-picture, database-queries, platform-checks, unsafe, platforms, \
         source-size, lint-markers, comments, scroller-requests, sync-engine, protected-data-folders\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn check_docs_runs_only_the_checks_that_read_docs() {
    let outcome = small_workspace("docs_checks")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&["--docs"]);

    assert_eq!(outcome.output, "layer-picture: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn check_docs_with_check_names_fails() {
    let outcome = small_workspace("docs_and_names").check(&["--docs", "layer-order"]);

    assert_eq!(
        outcome.output,
        "cargo xtask check takes either --docs or the names of checks, not both\n"
    );
    assert!(!outcome.succeeded);
}
