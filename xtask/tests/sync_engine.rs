use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const LAYERS_WITH_A_SYNC_ENGINE: &str = r#"
adapters = ["drawing-vello", "notebook-sync-net"]
test-only = ["notebook-test-support", "sync-test-server"]
tools = ["xtask"]
kit = ["geometry", "drawing", "drawing-vello", "sync-protocol", "sync-test-server"]
sync-engine = ["sync-protocol", "notebook-sync", "notebook-sync-net", "sync-test-server"]

[layers]
0 = ["geometry", "notebook-model", "sync-protocol"]
1 = ["drawing", "notebook-view", "notebook-sync-contract", "notebook-sync"]
2 = ["notebook-app"]
3 = ["notebook-desktop", "xtask"]

[[heavy]]
kind = "graphics"
libraries = ["wgpu", "vello_*"]
crates = ["drawing-vello"]
"#;

fn workspace_with_a_sync_engine(name: &str) -> Fixture {
    small_workspace(name)
        .layers(LAYERS_WITH_A_SYNC_ENGINE)
        .member("sync-protocol", &[])
        .member("notebook-sync-contract", &["notebook-model"])
        .member("notebook-sync", &["sync-protocol", "notebook-model"])
        .member("notebook-sync-net", &["notebook-sync", "sync-protocol"])
        .member("sync-test-server", &["sync-protocol"])
        .dependency("notebook-app", "notebook-sync-contract")
        .dependency("notebook-test-support", "notebook-sync")
        .dependency("notebook-test-support", "sync-test-server")
        .dependency("notebook-desktop", "notebook-sync-net")
        .dev_dependency("notebook-sync", "sync-test-server")
}

#[test]
fn the_engine_used_by_its_own_crates_the_programs_and_the_test_only_crates_passes() {
    let outcome =
        workspace_with_a_sync_engine("sync_engine_kept").check(&["sync-engine", "layer-order"]);

    assert_eq!(outcome.output, "sync-engine: ok\nlayer-order: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_below_the_programs_that_depends_on_an_engine_crate_fails_naming_both_and_the_rule() {
    let outcome = workspace_with_a_sync_engine("sync_engine_seen_by_app")
        .dependency("notebook-app", "notebook-sync")
        .dependency("notebook-view", "sync-protocol")
        .check(&["sync-engine"]);

    assert_eq!(
        outcome.output,
        "sync-engine | notebook-app -> notebook-sync | rule 12: notebook-app depends on notebook-sync, \
         a crate of the sync engine; only the sync engine's crates, the programs and tools of layer 3 \
         and the test-only crates depend on one, and every other crate sees the sync contract\n\
         sync-engine | notebook-view -> sync-protocol | rule 12: notebook-view depends on sync-protocol, \
         a crate of the sync engine; only the sync engine's crates, the programs and tools of layer 3 \
         and the test-only crates depend on one, and every other crate sees the sync contract\n\
         sync-engine: 2 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_test_dependency_on_an_engine_crate_fails_too() {
    let outcome = workspace_with_a_sync_engine("sync_engine_seen_by_app_tests")
        .dev_dependency("notebook-app", "sync-test-server")
        .check(&["sync-engine"]);

    assert!(
        outcome
            .output
            .starts_with("sync-engine | notebook-app -> sync-test-server | rule 12:")
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_workspace_whose_layers_file_names_no_sync_engine_passes() {
    let outcome = small_workspace("no_sync_engine").check(&["sync-engine"]);

    assert_eq!(outcome.output, "sync-engine: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_sync_engine_crate_that_is_not_in_the_workspace_fails_the_layers_file() {
    let outcome = workspace_with_a_sync_engine("sync_engine_unknown_crate")
        .without("notebook-sync-net")
        .layers(&LAYERS_WITH_A_SYNC_ENGINE.replace(
            "adapters = [\"drawing-vello\", \"notebook-sync-net\"]",
            "adapters = [\"drawing-vello\"]",
        ))
        .check(&["layers-file"]);

    assert_eq!(
        outcome.output,
        "layers-file | notebook-sync-net | rule 1: layers.toml lists notebook-sync-net, which is not a \
         crate of the workspace\nlayers-file: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
