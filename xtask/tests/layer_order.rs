use crate::fixture::{Fixture, SMALL_LAYERS};

fn small_workspace(name: &str) -> Fixture {
    Fixture::new(name)
        .layers(SMALL_LAYERS)
        .member("geometry", &[])
        .member("notebook-model", &[])
        .member("drawing", &["geometry"])
        .member("notebook-view", &["notebook-model", "geometry"])
        .member("notebook-app", &["notebook-view", "drawing"])
        .member("drawing-cpu", &["drawing"])
        .member("notebook-test-support", &["notebook-app"])
        .member("notebook-desktop", &["notebook-app", "drawing-cpu"])
        .member("xtask", &["notebook-test-support"])
}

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
         layer-order: 1 failure\n\
         \n\
         To allow a failure, add its first two fields and a reason to exceptions.txt: \
         check | place | reason\n"
    );
    assert!(!outcome.succeeded);
}
