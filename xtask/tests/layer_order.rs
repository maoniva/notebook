use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn a_workspace_that_keeps_the_layers_passes() {
    let outcome = small_workspace("layers_kept").check(&["layer-order"]);

    assert_eq!(outcome.output, "layer-order: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_dependency_on_a_higher_layer_fails_naming_both_crates_and_the_rule() {
    let outcome = small_workspace("higher_layer")
        .dependency("notebook-model", "drawing")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order | notebook-model -> drawing | rule 1: notebook-model (layer 0) depends on \
         drawing (layer 1); a crate depends only on crates in a lower layer\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_dependency_on_the_same_layer_fails() {
    let outcome = small_workspace("same_layer")
        .dependency("notebook-view", "drawing")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order | notebook-view -> drawing | rule 1: notebook-view (layer 1) depends on \
         drawing (layer 1); a crate depends only on crates in a lower layer\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_test_dependency_on_the_same_layer_fails() {
    let outcome = small_workspace("same_layer_in_tests")
        .dev_dependency("notebook-view", "drawing")
        .check(&["layer-order"]);

    assert!(
        outcome
            .output
            .starts_with("layer-order | notebook-view -> drawing | rule 1:")
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_below_the_top_layer_using_an_adapter_fails() {
    let outcome = small_workspace("adapter_below_top")
        .dependency("notebook-app", "drawing-vello")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order | notebook-app -> drawing-vello | rule 1: notebook-app depends on the adapter \
         drawing-vello; an adapter is used only by layer 3 and by tests\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_test_using_an_adapter_passes() {
    let outcome = small_workspace("adapter_in_tests")
        .dev_dependency("notebook-view", "drawing-vello")
        .check(&["layer-order"]);

    assert_eq!(outcome.output, "layer-order: ok\n");
}

#[test]
fn an_adapter_using_the_top_layer_fails() {
    let outcome = small_workspace("adapter_on_top")
        .dependency("drawing-vello", "xtask")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order | drawing-vello -> xtask | rule 1: drawing-vello depends on xtask (layer 3); an \
         adapter or a test-only crate depends only on crates below layer 3\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_program_using_a_test_only_crate_fails() {
    let outcome = small_workspace("test_only_in_program")
        .dependency("notebook-desktop", "notebook-test-support")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order | notebook-desktop -> notebook-test-support | rule 1: notebook-desktop depends \
         on notebook-test-support, which is used only by tests and tools\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}

#[test]
fn a_test_using_a_test_only_crate_passes() {
    let outcome = small_workspace("test_only_in_tests")
        .dev_dependency("notebook-desktop", "notebook-test-support")
        .check(&["layer-order"]);

    assert_eq!(outcome.output, "layer-order: ok\n");
}
