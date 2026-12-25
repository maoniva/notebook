use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: branches other than origin/main, origin/phase-* and origin/spec-*, commits \
                           not fetched since the last fetch, a rule's text in docs/architecture.md, which is \
                           compared through its checks' names, and the sync Worker's migration tags (docs/not-yet.md)\n";
const HASHES: &str = "crates/notebook-store-sqlite/tests/library_file.rs";
const SYNC_TABLES: &str = "crates/notebook-sync/src/sync_tables.rs";

fn schema_hashes(lines: &str) -> String {
    format!("use rusqlite::Connection;\n\nconst SCHEMA_HASHES: [(i64, &str); 3] = [\n{lines}];\n")
}

fn check_file(name: &str, rule: u8) -> String {
    format!(
        "pub const CHECK: Check = Check {{\n    name: \"{name}\",\n    rule: {rule},\n    summary: \"s\",\n}};\n"
    )
}

fn sync_tables(second_step: &str) -> String {
    format!(
        "pub const SYNC_FILE_PART: FilePart = FilePart {{\n    name: \"sync\",\n    steps: &[VERSION_1, VERSION_2],\n}};\n\n\
         const VERSION_1: &str = \"\nthe first step\n\";\n\n\
         const VERSION_2: &str = \"\n{second_step}\n\";\n"
    )
}

#[test]
fn a_library_file_version_another_branch_took_for_other_tables_fails_naming_both_hashes() {
    let ours = schema_hashes("    (1, \"a1\"),\n    (2, \"a2\"),\n    (3, \"ours3\"),\n");
    let theirs = schema_hashes("    (1, \"a1\"),\n    (2, \"a2\"),\n    (3, \"theirs3\"),\n");
    let same = schema_hashes("    (1, \"a1\"),\n    (2, \"a2\"),\n    (3, \"ours3\"),\n");
    let fixture = small_workspace("shared_numbers_library").file(HASHES, &ours);
    let outcome = fixture
        .tracked_by_git(&[HASHES])
        .remote_branch("origin/phase-4-tags", &[(HASHES, &theirs)])
        .remote_branch("origin/spec-tables", &[(HASHES, &theirs)])
        .remote_branch("origin/phase-4-same", &[(HASHES, &same)])
        .remote_branch("origin/research/tags", &[(HASHES, &theirs)])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers | origin/phase-4-tags: library file version 3 | rule 21: library file version 3 is the \
         tables of hash ours3 here and the tables of hash theirs3 on origin/phase-4-tags; the branch that merges \
         second takes the next number\n\
         shared-numbers | origin/spec-tables: library file version 3 | rule 21: library file version 3 is the \
         tables of hash ours3 here and the tables of hash theirs3 on origin/spec-tables; the branch that merges \
         second takes the next number\n\
         shared-numbers: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_branch_already_merged_into_this_one_is_skipped() {
    let ours = schema_hashes("    (1, \"a1\"),\n    (2, \"a2\"),\n    (3, \"ours3\"),\n");
    let old = schema_hashes("    (1, \"a1\"),\n    (2, \"a2\"),\n    (3, \"old3\"),\n");
    let fixture = small_workspace("shared_numbers_merged").file(HASHES, &ours);
    let outcome = fixture
        .tracked_by_git(&[HASHES])
        .merged_remote_branch("origin/phase-2-sidebars", &[(HASHES, &old)])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_decision_record_or_open_question_number_another_branch_took_for_another_file_fails() {
    let readme = "# Open questions\n";
    let fixture = small_workspace("shared_numbers_files")
        .file("docs/adr/0001-clean-rewrite.md", "# 1\n")
        .file("docs/adr/0002-flat-blocks.md", "# 2\n")
        .file("docs/open-questions/README.md", readme)
        .file("docs/open-questions/0003-scrolling.md", "# 3\n");
    let outcome = fixture
        .tracked_by_git(&[
            "docs/adr/0001-clean-rewrite.md",
            "docs/adr/0002-flat-blocks.md",
            "docs/open-questions/README.md",
            "docs/open-questions/0003-scrolling.md",
        ])
        .remote_branch(
            "origin/main",
            &[
                ("docs/adr/0001-clean-rewrite.md", "# 1\n"),
                ("docs/adr/0002-one-host-contract.md", "# 2\n"),
                ("docs/open-questions/README.md", readme),
                ("docs/open-questions/0003-window-width.md", "# 3\n"),
                ("docs/open-questions/0004-photos.md", "# 4\n"),
            ],
        )
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers | origin/main: decision record 0002 | rule 21: decision record 0002 is \
         docs/adr/0002-flat-blocks.md here and docs/adr/0002-one-host-contract.md on origin/main; the branch \
         that merges second takes the next number\n\
         shared-numbers | origin/main: open question 0003 | rule 21: open question 0003 is \
         docs/open-questions/0003-scrolling.md here and docs/open-questions/0003-window-width.md on origin/main; \
         the branch that merges second takes the next number\n\
         shared-numbers: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_number_taken_twice_in_this_tree_fails_without_a_repository() {
    let outcome = small_workspace("shared_numbers_doubled")
        .file("docs/adr/0002-flat-blocks.md", "# 2\n")
        .file("docs/adr/0002-one-host-contract.md", "# 2\n")
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers | decision record 0002 | rule 21: decision record 0002 is taken twice here, by \
         docs/adr/0002-flat-blocks.md and docs/adr/0002-one-host-contract.md; the one merged second takes the \
         next number\n\
         shared-numbers: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_rule_number_another_branch_gave_another_check_fails() {
    let ours = check_file("library-versions", 20);
    let fixture = small_workspace("shared_numbers_rules")
        .file("xtask/src/checks/comments.rs", &check_file("comments", 10))
        .file(
            "xtask/src/checks/layer_order.rs",
            &check_file("layer-order", 1),
        )
        .file(
            "xtask/src/checks/layers_file.rs",
            &check_file("layers-file", 1),
        )
        .file("xtask/src/checks/library_versions.rs", &ours);
    let outcome = fixture
        .tracked_by_git(&[
            "xtask/src/checks/comments.rs",
            "xtask/src/checks/layer_order.rs",
            "xtask/src/checks/layers_file.rs",
            "xtask/src/checks/library_versions.rs",
        ])
        .remote_branch(
            "origin/phase-4-checks",
            &[
                ("xtask/src/checks/comments.rs", &check_file("comments", 10)),
                (
                    "xtask/src/checks/layer_order.rs",
                    &check_file("layer-order", 1),
                ),
                (
                    "xtask/src/checks/glossary_terms.rs",
                    &check_file("glossary-terms", 20),
                ),
            ],
        )
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers | origin/phase-4-checks: rule 20 | rule 21: rule 20 is the check library-versions here \
         and the check glossary-terms on origin/phase-4-checks; the branch that merges second takes the next \
         number\n\
         shared-numbers: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_step_of_the_sync_file_part_another_branch_wrote_otherwise_fails() {
    let ours = sync_tables("the step that keeps held records");
    let theirs = sync_tables("the step that keeps kept records");
    let fixture = small_workspace("shared_numbers_sync_part").file(SYNC_TABLES, &ours);
    let outcome = fixture
        .tracked_by_git(&[SYNC_TABLES])
        .remote_branch("origin/phase-4-sync", &[(SYNC_TABLES, &theirs)])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers | origin/phase-4-sync: sync file part step 2 | rule 21: sync file part step 2 is the \
         SQL of fingerprint baf81630 here and the SQL of fingerprint 98100025 on origin/phase-4-sync; the branch \
         that merges second takes the next number\n\
         shared-numbers: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_repository_with_no_branch_of_origin_passes() {
    let fixture =
        small_workspace("shared_numbers_no_branch").file("docs/adr/0001-clean-rewrite.md", "# 1\n");
    let outcome = fixture
        .tracked_by_git(&["docs/adr/0001-clean-rewrite.md"])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        "shared-numbers: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_step_list_that_rustfmt_wrapped_is_read_across_its_lines() {
    let ours = sync_tables("the step that keeps held records").replace(
        "steps: &[VERSION_1, VERSION_2],",
        "steps: &[\n        VERSION_1,\n        VERSION_2,\n    ],",
    );
    let theirs = sync_tables("the step that keeps kept records");
    let fixture = small_workspace("shared_numbers_wrapped_steps").file(SYNC_TABLES, &ours);
    let outcome = fixture
        .tracked_by_git(&[SYNC_TABLES])
        .remote_branch("origin/phase-4-sync", &[(SYNC_TABLES, &theirs)])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output.lines().next(),
        Some(
            "shared-numbers | origin/phase-4-sync: sync file part step 2 | rule 21: sync file part step 2 is the \
             SQL of fingerprint baf81630 here and the SQL of fingerprint 98100025 on origin/phase-4-sync; the \
             branch that merges second takes the next number"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_sync_file_part_whose_steps_cannot_be_read_cannot_run() {
    let unread =
        sync_tables("the step").replace("steps: &[VERSION_1, VERSION_2],", "steps: STEPS,");
    let outcome = small_workspace("shared_numbers_unread_steps")
        .file(SYNC_TABLES, &unread)
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        format!(
            "shared-numbers: could not run: crates/notebook-sync/src/sync_tables.rs declares SYNC_FILE_PART, but \
             none of its steps could be read from a list `steps: &[...]` of consts written as one string each\n{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_repository_with_notebook_store_but_without_a_source_of_numbers_cannot_run() {
    let outcome = small_workspace("shared_numbers_moved")
        .member("notebook-store", &[])
        .tracked_by_git(&["crates/notebook-store/Cargo.toml"])
        .check(&["shared-numbers"]);

    assert_eq!(
        outcome.output,
        format!(
            "shared-numbers: could not run: crates/notebook-store-sqlite/tests/library_file.rs is missing from a \
             git repository that holds crates/notebook-store, so the numbers it holds cannot be compared\n{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}
