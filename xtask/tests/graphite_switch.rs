use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn skia_with_ganesh_alone_passes() {
    let outcome = small_workspace("graphite_switch_off")
        .library("skia-safe", &[])
        .feature("skia-safe", "ganesh")
        .feature("skia-safe", "graphite")
        .dependency("drawing-vello", "skia-safe/ganesh")
        .check(&["graphite-switch"]);

    assert_eq!(outcome.output, "graphite-switch: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_that_turns_graphite_on_with_no_build_switch_fails() {
    let outcome = small_workspace("graphite_switch_on")
        .library("skia-safe", &[])
        .feature("skia-safe", "graphite")
        .dependency("notebook-desktop", "skia-safe/graphite")
        .check(&["graphite-switch"]);

    assert_eq!(
        outcome.output,
        "graphite-switch | skia-safe/graphite | rule 3: the workspace's build turns on Skia's Graphite with no \
         build switch on; only the Graphite comparison's features graphite-vulkan and graphite-metal may turn it \
         on (docs/open-questions/0013-graphite.md)\n\
         graphite-switch: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
