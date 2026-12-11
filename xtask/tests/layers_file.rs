use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

#[test]
fn a_file_that_places_every_crate_once_passes() {
    let outcome = small_workspace("layers_file_kept").check(&["layers-file"]);

    assert_eq!(outcome.output, "layers-file: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_the_file_does_not_place_fails() {
    let outcome = small_workspace("layers_file_unplaced")
        .member("text-layout", &[])
        .check(&["layers-file"]);

    assert_eq!(
        outcome.output,
        "layers-file | text-layout | rule 1: text-layout is a crate of the workspace and \
         layers.toml does not place it\n\
         layers-file: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_listed_crate_that_is_not_in_the_workspace_fails() {
    let outcome = small_workspace("layers_file_missing_crate")
        .without("notebook-test-support")
        .check(&["layers-file"]);

    assert_eq!(
        outcome.output,
        "layers-file | notebook-test-support | rule 1: layers.toml lists notebook-test-support, \
         which is not a crate of the workspace\n\
         layers-file: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_screen_crate_or_a_crate_of_the_blocking_work_rule_that_is_not_in_the_workspace_fails() {
    let layers = SMALL_LAYERS.replacen(
        "adapters",
        "screen-crates = [\"notebook-sidebar\"]\nno-blocking-work = [\"notebook-sidebar-search\"]\n\
         blocking-work = [\"notebook-store\"]\nadapters",
        1,
    );
    let outcome = small_workspace("layers_file_unknown_rule_crates")
        .layers(&layers)
        .check(&["layers-file"]);

    assert_eq!(
        outcome.output,
        "layers-file | notebook-sidebar | rule 1: layers.toml lists notebook-sidebar, \
         which is not a crate of the workspace\n\
         layers-file | notebook-sidebar-search | rule 1: layers.toml lists notebook-sidebar-search, \
         which is not a crate of the workspace\n\
         layers-file | notebook-store | rule 1: layers.toml lists notebook-store, \
         which is not a crate of the workspace\n\
         layers-file: 3 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_missing_layers_file_stops_the_checks_that_need_it() {
    let outcome = small_workspace("layers_file_absent")
        .layers_absent()
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order: could not run: cannot read layers.toml: No such file or directory (os error 2)\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
