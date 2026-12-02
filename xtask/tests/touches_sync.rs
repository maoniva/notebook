use crate::fixture::Fixture;

const LAYERS_WITH_A_SYNC_ENGINE: &str = r#"
adapters = []
test-only = ["sync-test-server"]
tools = []
kit = []
heavy = []
sync-engine = ["notebook-sync", "sync-test-server"]

[layers]
0 = ["notebook-model"]
1 = ["notebook-sync"]
"#;

fn workspace_with_a_sync_engine(name: &str) -> Fixture {
    Fixture::new(name).layers(LAYERS_WITH_A_SYNC_ENGINE)
}

#[test]
fn a_push_that_changes_the_worker_touches_sync() {
    let outcome = workspace_with_a_sync_engine("touches_sync_worker")
        .touches_sync("docs/tasks.md\nservices/sync/src/Worker.ts\n");

    assert_eq!(outcome.output, "yes: services/sync/src/Worker.ts\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_push_that_changes_a_crate_of_the_sync_engine_touches_sync() {
    let outcome = workspace_with_a_sync_engine("touches_sync_engine")
        .touches_sync("crates/sync-test-server/tests/main.rs\n");

    assert_eq!(
        outcome.output,
        "yes: crates/sync-test-server/tests/main.rs\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_push_that_changes_the_sync_contract_touches_sync() {
    let outcome = workspace_with_a_sync_engine("touches_sync_contract")
        .touches_sync("crates/notebook-sync-contract/src/lib.rs\n");

    assert_eq!(
        outcome.output,
        "yes: crates/notebook-sync-contract/src/lib.rs\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_push_that_changes_the_scripts_that_run_the_real_worker_tests_touches_sync() {
    for path in ["tools/sync-worker.sh", ".config/nextest.toml"] {
        let outcome =
            workspace_with_a_sync_engine("touches_sync_scripts").touches_sync(&format!("{path}\n"));

        assert_eq!(outcome.output, format!("yes: {path}\n"));
        assert!(outcome.succeeded);
    }
}

#[test]
fn a_push_that_changes_only_other_crates_and_files_does_not_touch_sync() {
    let outcome = workspace_with_a_sync_engine("touches_sync_none").touches_sync(
        "crates/notebook-model/src/lib.rs\ncrates/notebook-syncing/src/lib.rs\nservices/other/x.ts\n\
         tools/sync-worker-two.sh\nlayers.toml\n",
    );

    assert_eq!(outcome.output, "no\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_workspace_without_a_layers_file_fails() {
    let outcome = Fixture::new("touches_sync_no_layers").touches_sync("services/sync/x.ts\n");

    assert!(
        outcome
            .output
            .starts_with("touches-sync: cannot read layers.toml")
    );
    assert!(!outcome.succeeded);
}
