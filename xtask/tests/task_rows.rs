use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const NOT_CHECKED: &str = "  not checked: tasks named outside tables, and the Task column of the table of what each \
                           task leaves on disk\n";

const LTCONF: &str = "name: notebook-rust

init:
  script: tools/warm-worktree.sh

tasks:
  build: cargo build --locked --workspace
  check: cargo xtask check
  verify:
    cmd: tools/verify.sh
    testThreads: share
  speed: tools/speed.sh
  speed-typing: cargo xtask speed typing
  format:
    cmd: cargo fmt --all
    class: light
";

const TASKS: &str = "# Tasks

| Command | What it does |
|---|---|
| `tools/setup-linux.sh` | Installs what the machine lacks |
| `livetree task build` | Builds every crate |
| `livetree task check` | Runs every check; `livetree task check -- --docs` runs the ones that read Markdown |
| `livetree task verify` | Runs `livetree task check` and the tests |
| `livetree task speed` | Measures; `speed-typing` measures typing alone |
| `livetree task format` | Formats |

Run `livetree task --heavy -- cargo test` for heavy work.
";

const AGENTS: &str = "# Notebook

| Command | What it does |
|---|---|
| `livetree task build`, `check`, `format` | Build, check, format |
";

fn workspace_with_tasks(name: &str) -> Fixture {
    small_workspace(name)
        .file(".ltconf", LTCONF)
        .file("docs/tasks.md", TASKS)
        .file("AGENTS.md", AGENTS)
}

#[test]
fn tasks_that_each_have_their_row_pass() {
    let outcome = workspace_with_tasks("task_rows_kept").check(&["task-rows"]);

    assert_eq!(outcome.output, "task-rows: ok\n".to_owned() + NOT_CHECKED);
    assert!(outcome.succeeded);
}

#[test]
fn a_task_without_a_row_fails_naming_the_task() {
    let outcome = workspace_with_tasks("task_rows_missing")
        .file(
            ".ltconf",
            &format!("{LTCONF}  clipboard: tools/clipboard-linux.sh\n  speed-saving: cargo xtask speed saving\n"),
        )
        .check(&["task-rows"]);

    assert_eq!(
        outcome.output,
        "task-rows | clipboard | rule 15: .ltconf has the task clipboard, which has no row in docs/tasks.md\n\
         task-rows | speed-saving | rule 15: .ltconf has the task speed-saving, which has no row in docs/tasks.md\n\
         task-rows: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_task_named_in_another_tasks_row_has_no_row_of_its_own() {
    let outcome = workspace_with_tasks("task_rows_other_family")
        .file(
            ".ltconf",
            &format!("{LTCONF}  typing: cargo xtask speed typing\n"),
        )
        .file(
            "docs/tasks.md",
            &TASKS.replace(
                "`speed-typing` measures",
                "`speed-typing` and `typing` measure",
            ),
        )
        .check(&["task-rows"]);

    assert_eq!(
        outcome.output,
        "task-rows | typing | rule 15: .ltconf has the task typing, which has no row in docs/tasks.md\n\
         task-rows: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_table_naming_a_task_that_ltconf_lacks_fails_at_its_line() {
    let outcome = workspace_with_tasks("task_rows_unknown")
        .file(
            "docs/tasks.md",
            &format!("{TASKS}\n| Task | Notes |\n|---|---|\n| `livetree task drive` | Drives |\n"),
        )
        .file(
            "AGENTS.md",
            &AGENTS.replace("`check`, `format`", "`check`, `lint`, `format`"),
        )
        .check(&["task-rows"]);

    assert_eq!(
        outcome.output,
        "task-rows | docs/tasks.md | rule 15: docs/tasks.md:16 names livetree task drive, which .ltconf does \
         not have\n\
         task-rows | AGENTS.md | rule 15: AGENTS.md:5 names livetree task lint, which .ltconf does not have\n\
         task-rows: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
