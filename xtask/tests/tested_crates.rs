use crate::fixture::small_workspace;

#[test]
fn a_change_to_a_crate_nothing_depends_on_tests_only_that_crate() {
    let outcome = small_workspace("tested_crates_leaf").tested_crates_after(
        &[("crates/notebook-desktop/src/lib.rs", "pub struct Window;\n")],
        &["base"],
    );

    assert_eq!(
        outcome.output,
        "-p notebook-desktop\n\
         tested-crates: these crates, or files their tests read, differ from base: notebook-desktop; these depend \
         on them: none\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_change_to_a_crate_others_depend_on_tests_it_and_every_crate_that_reaches_it() {
    let outcome = small_workspace("tested_crates_dependents").tested_crates_after(
        &[(
            "crates/drawing/src/lib.rs",
            "use geometry as _;\npub struct Picture;\n",
        )],
        &["base"],
    );

    assert_eq!(
        outcome.output,
        "-p drawing -p drawing-skia -p notebook-app -p notebook-desktop -p notebook-test-support -p xtask\n\
         tested-crates: these crates, or files their tests read, differ from base: drawing; these depend on them: \
         drawing-skia, notebook-app, notebook-desktop, notebook-test-support, xtask\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_whose_tests_use_the_changed_crate_is_tested_but_not_the_crates_that_depend_on_it() {
    let outcome = small_workspace("tested_crates_dev_dependency")
        .dev_dependency("notebook-model", "drawing-skia")
        .tested_crates_after(
            &[("crates/drawing-skia/src/lib.rs", "pub struct Surface;\n")],
            &["base"],
        );

    assert_eq!(
        outcome.output,
        "-p drawing-skia -p notebook-desktop -p notebook-model\n\
         tested-crates: these crates, or files their tests read, differ from base: drawing-skia; these depend on \
         them: notebook-desktop, notebook-model\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_change_to_what_every_crate_builds_or_runs_with_tests_every_crate() {
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "clippy.toml",
        ".cargo/config.toml",
        ".config/nextest.toml",
        ".github/workflows/checks.yml",
        "tools/verify.sh",
        "tools/ci-image/Dockerfile",
        "tools/setup-ci-linux.sh",
        "tools/install-nextest.sh",
        "assets/fonts/Inter-Latin.ttf",
        "xtask/src/main.rs",
    ] {
        let outcome = small_workspace("tested_crates_every_crate")
            .tested_crates_after(&[(path, "changed\n")], &["base"]);

        assert_eq!(
            outcome.output,
            format!(
                "--workspace\ntested-crates: every crate, since {path} differs from base and every crate's build or \
                 tests may read it\n"
            )
        );
        assert!(outcome.succeeded);
    }
}

#[test]
fn a_change_to_a_file_some_crates_tests_read_tests_those_crates_and_their_dependents() {
    let outcome = small_workspace("tested_crates_read_file")
        .member("sync-test-server", &[])
        .tested_crates_after(
            &[
                (
                    "tools/worktree-scratch-folder.sh",
                    "worktree_scratch_folder=/var/tmp\n",
                ),
                ("services/sync/wrangler.toml", "name = \"sync\"\n"),
            ],
            &["base"],
        );

    assert_eq!(
        outcome.output,
        "-p notebook-test-support -p sync-test-server -p xtask\n\
         tested-crates: these crates, or files their tests read, differ from base: notebook-test-support, \
         sync-test-server, xtask; these depend on them: none\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_change_to_a_tool_no_crate_reads_tests_only_xtask() {
    let outcome = small_workspace("tested_crates_tool").tested_crates_after(
        &[
            ("tools/drive-linux.sh", "#!/bin/sh\n"),
            ("services/sync/src/index.ts", "export {};\n"),
        ],
        &["base"],
    );

    assert_eq!(
        outcome.output,
        "-p xtask\ntested-crates: these crates, or files their tests read, differ from base: xtask; these depend on \
         them: none\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_file_read_by_a_crate_the_workspace_lacks_tests_every_crate() {
    let outcome = small_workspace("tested_crates_missing_reader").tested_crates_after(
        &[("services/sync/wrangler.toml", "name = \"sync\"\n")],
        &["base"],
    );

    assert_eq!(
        outcome.output,
        "--workspace\ntested-crates: every crate, since sync-test-server, whose tests read files outside it, is not a \
         crate of the workspace\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_file_in_the_crates_folder_but_in_no_crate_tests_every_crate() {
    let outcome = small_workspace("tested_crates_no_crate")
        .tested_crates_after(&[("apps/ios/Info.plist", "<plist/>\n")], &["base"]);

    assert_eq!(
        outcome.output,
        "--workspace\ntested-crates: every crate, since apps/ios/Info.plist differs from base and is in no crate\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_change_only_to_files_no_test_reads_tests_no_crate() {
    let outcome = small_workspace("tested_crates_docs").tested_crates_after(
        &[
            ("docs/tasks.md", "# Tasks\n"),
            ("AGENTS.md", "# Notebook\n"),
            ("layers.toml", "[layers]\n"),
            ("exceptions.txt", "\n"),
        ],
        &["base"],
    );

    assert_eq!(
        outcome.output,
        "\ntested-crates: no crate, since no crate or file its tests read differs from base\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_run_without_a_base_tests_every_crate() {
    let outcome = small_workspace("tested_crates_no_base").tested_crates_after(
        &[("crates/notebook-desktop/src/lib.rs", "pub struct Window;\n")],
        &[],
    );

    assert_eq!(
        outcome.output,
        "--workspace\ntested-crates: every crate, since no base is named, as on a push\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_base_that_is_not_a_commit_here_tests_every_crate() {
    let outcome = small_workspace("tested_crates_unknown_base").tested_crates_after(
        &[("crates/notebook-desktop/src/lib.rs", "pub struct Window;\n")],
        &["0123456789abcdef0123456789abcdef01234567"],
    );

    assert_eq!(
        outcome.output,
        "--workspace\ntested-crates: every crate, since the base 0123456789abcdef0123456789abcdef01234567 has no \
         merge base with HEAD here\n"
    );
    assert!(outcome.succeeded);
}
