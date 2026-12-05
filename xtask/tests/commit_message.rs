use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CONFLICT_LIST_REFUSED: &str = "commit-msg: the message holds git's list of conflicted files (a line \
\"Conflicts:\" and the paths under it); delete the list\n";

const ADD_THE_LINE: &str = "add a line to the message that starts with \"Expected value:\" and says why the old \
value was wrong, such as \"Expected value: the toolbar floats 15 from the selection now, as iOS's edit menu does\"; \
a test that fails is fixed in the code it tests instead (CODING_STANDARDS.md, \"Tests\")\n";

struct Run {
    succeeded: bool,
    errors: String,
}

struct Repository {
    root: PathBuf,
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn expected_values_refused(changes: &str) -> String {
    format!("commit-msg: the commit changes what existing tests expect:\n{changes}{ADD_THE_LINE}")
}

impl Repository {
    fn new(name: &str) -> Self {
        let root = crate::scratch::test_folder(&format!("commit-message-{name}"));
        let _gone = fs::remove_dir_all(&root);
        let repository = Self {
            root: root.join("main"),
        };
        fs::create_dir_all(&repository.root).expect("a scratch folder");
        repository.git(&["init", "--quiet", "--initial-branch=main"]);
        repository.git(&["config", "core.hooksPath", ".githooks"]);
        for file in [".githooks/commit-msg", "tools/check-commit-message.py"] {
            fs::create_dir_all(repository.root.join(file).parent().expect("a folder"))
                .expect("a folder");
            fs::copy(repository_root().join(file), repository.root.join(file)).expect("a copy");
        }
        repository
            .write("scripts/stored-images/toolbar.png", "the toolbar")
            .write("scripts/stored-images/caret.png", "the caret")
            .write("scripts/caret.script", "note\n  body \"One\"\nexpect frame\nexpect viewport offset 0\non A: expect sync status up to date\n")
            .write("crates/model/tests/main.rs", "assert_eq!(width(), 12);\n")
            .write("notes.txt", "one\n");
        repository.commit(&["--all", "--message", "Start"]);
        repository
    }

    fn write(&self, path: &str, text: &str) -> &Self {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
        self
    }

    fn run(arguments: &[&str], folder: &Path) -> Run {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(folder)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_EDITOR", "true")
            .env("LC_ALL", "C")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("git runs");
        Run {
            succeeded: output.status.success(),
            errors: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn git(&self, arguments: &[&str]) -> Run {
        Self::run(arguments, &self.root)
    }

    fn commit(&self, arguments: &[&str]) -> Run {
        self.git(&["add", "--all"]);
        let mut all = vec!["commit", "--quiet"];
        all.extend_from_slice(arguments);
        self.git(&all)
    }

    fn check_commit(&self, commit: &str) -> Run {
        let output = Command::new("python3")
            .arg(repository_root().join("tools/check-commit-message.py"))
            .args(["--commit", commit])
            .current_dir(&self.root)
            .output()
            .expect("python3 runs the tool");
        Run {
            succeeded: output.status.success(),
            errors: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn conflicted_merge(&self) {
        self.git(&["checkout", "--quiet", "-b", "side"]);
        self.write("notes.txt", "side\n").commit(&["-m", "Side"]);
        self.git(&["checkout", "--quiet", "main"]);
        self.write("notes.txt", "main\n").commit(&["-m", "Main"]);
        assert!(!self.git(&["merge", "--quiet", "side"]).succeeded);
        self.write("notes.txt", "both\n");
        self.git(&["add", "notes.txt"]);
    }

    fn remove(self) {
        fs::remove_dir_all(self.root.parent().expect("the scratch folder")).expect("it goes");
    }
}

const fn outcome(run: &Run) -> (bool, &str) {
    (run.succeeded, run.errors.as_str())
}

#[test]
fn a_merge_message_that_keeps_the_conflict_list_is_refused_and_one_git_strips_passes() {
    let repository = Repository::new("conflict-list");
    repository.conflicted_merge();

    let kept = repository.git(&["commit", "--quiet", "--no-edit"]);
    let stripped = repository.git(&["commit", "--quiet"]);

    assert_eq!(outcome(&kept), (false, CONFLICT_LIST_REFUSED));
    assert_eq!(outcome(&stripped), (true, ""));
    repository.remove();
}

#[test]
fn a_conflict_list_written_without_comments_is_refused_and_the_word_alone_passes() {
    let repository = Repository::new("conflict-list-uncommented");
    repository.write("notes.txt", "two\n");
    let message = repository.root.join("../message");
    fs::write(&message, "Merge side\n\nConflicts:\n\tnotes.txt\n").expect("a message");
    let path = message.to_str().expect("a path");

    let listed = repository.commit(&["--file", path]);
    fs::write(&message, "Settle the notes\n\nConflicts: none were left.\n").expect("a message");
    let mentioned = repository.commit(&["--file", path]);

    assert_eq!(outcome(&listed), (false, CONFLICT_LIST_REFUSED));
    assert_eq!(outcome(&mentioned), (true, ""));
    repository.remove();
}

#[test]
fn a_changed_stored_image_needs_a_line_saying_why_the_old_one_was_wrong() {
    let repository = Repository::new("stored-image");
    repository.write("scripts/stored-images/toolbar.png", "a fainter shadow");

    let silent = repository.commit(&["-m", "Draw a fainter shadow"]);
    let empty = repository.commit(&["-m", "Draw a fainter shadow\n\nExpected value:"]);
    let said = repository.git(&[
        "commit",
        "--quiet",
        "--all",
        "-m",
        "Draw a fainter shadow\n\nExpected value: the shadow is as faint as iOS's own now",
    ]);

    let refused =
        expected_values_refused("  scripts/stored-images/toolbar.png: the stored image\n");
    assert_eq!(outcome(&silent), (false, refused.as_str()));
    assert_eq!(outcome(&empty), (false, refused.as_str()));
    assert_eq!(outcome(&said), (true, ""));
    repository.remove();
}

#[test]
fn a_new_deleted_or_moved_stored_image_needs_no_line() {
    let repository = Repository::new("stored-image-moved");

    let added = repository
        .write("scripts/stored-images/menu.png", "the menu")
        .commit(&["-m", "Store the menu"]);
    let moved = repository.git(&[
        "mv",
        "scripts/stored-images/menu.png",
        "scripts/stored-images/note-menu.png",
    ]);
    let moved_commit = repository.commit(&["-m", "Name the menu after its note"]);
    fs::remove_file(repository.root.join("scripts/stored-images/note-menu.png")).expect("it goes");
    let deleted = repository.commit(&["-m", "Drop the menu"]);

    assert!(moved.succeeded);
    assert_eq!(outcome(&added), (true, ""));
    assert_eq!(outcome(&moved_commit), (true, ""));
    assert_eq!(outcome(&deleted), (true, ""));
    repository.remove();
}

#[test]
fn a_script_that_loses_an_expectation_needs_a_line_and_one_that_gains_or_moves_one_does_not() {
    let repository = Repository::new("script");

    let gained = repository
        .write("scripts/caret.script", "note\n  body \"One\"\nexpect frame\nexpect viewport offset 0\non A: expect sync status up to date\nexpect handled\n")
        .commit(&["-m", "Expect the click handled"]);
    let moved = repository
        .write("scripts/caret.script", "note\n  body \"Two\"\nexpect viewport offset  0\nexpect frame\non A: expect sync status up to date\nexpect handled\n")
        .commit(&["-m", "Expect the offset first, with a note of other text"]);
    let changed = repository
        .write("scripts/caret.script", "note\n  body \"Two\"\nexpect viewport offset 12\nexpect frame\non A: expect sync status syncing\n")
        .commit(&["-m", "Scroll on"]);

    assert_eq!(outcome(&gained), (true, ""));
    assert_eq!(outcome(&moved), (true, ""));
    let refused = expected_values_refused(
        "  scripts/caret.script: expect viewport offset 0\n  scripts/caret.script: on A: expect sync status up \
         to date\n  scripts/caret.script: expect handled\n",
    );
    assert_eq!(outcome(&changed), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn a_renamed_script_counts_as_the_one_it_was_and_a_new_one_does_not() {
    let repository = Repository::new("script-renamed");
    repository.git(&[
        "mv",
        "scripts/caret.script",
        "scripts/caret-at-the-start.script",
    ]);
    repository.write(
        "scripts/caret-at-the-start.script",
        "note\n  body \"One\"\nexpect frame\nexpect viewport offset 8\non A: expect sync status up to date\n",
    );

    let renamed = repository.commit(&["-m", "Name the caret script after where it starts"]);
    repository.git(&["reset", "--quiet", "--hard"]);
    let added = repository
        .write(
            "scripts/menu.script",
            "note\n  body \"One\"\nexpect frame\n",
        )
        .commit(&["-m", "Script the menu"]);

    let refused = expected_values_refused("  scripts/caret.script: expect viewport offset 0\n");
    assert_eq!(outcome(&renamed), (false, refused.as_str()));
    assert_eq!(outcome(&added), (true, ""));
    repository.remove();
}

#[test]
fn a_deleted_script_needs_no_line() {
    let repository = Repository::new("script-deleted");
    fs::remove_file(repository.root.join("scripts/caret.script")).expect("it goes");

    let deleted = repository.commit(&["-m", "Drop the caret script"]);

    assert_eq!(outcome(&deleted), (true, ""));
    repository.remove();
}

#[test]
fn a_changed_rust_assertion_needs_a_line_saying_why_the_old_one_was_wrong() {
    let repository = Repository::new("rust-assertion");
    repository.write(
        "crates/model/tests/main.rs",
        "assert_eq!(width(), 14);\nprop_assert!(\n    height() > 0,\n    \"a height\"\n);\n",
    );
    repository.commit(&[
        "-m",
        "Assert a height\n\nExpected value: the model is 14 wide since its margins grew",
    ]);

    let changed = repository
        .write("crates/model/tests/main.rs", "assert_eq!(width(), 16);\n")
        .commit(&["-m", "Widen the model"]);
    let said = repository
        .write("crates/model/tests/main.rs", "assert_eq!(width(), 18);\n")
        .commit(&[
            "-m",
            "Widen the model\n\nExpected value: the model is as wide as its notebook now",
        ]);

    let refused = expected_values_refused(
        "  crates/model/tests/main.rs: assert_eq!(width(), 14)\n  crates/model/tests/main.rs: prop_assert!( \
         height() > 0, \"a height\" )\n",
    );
    assert_eq!(outcome(&changed), (false, refused.as_str()));
    assert_eq!(outcome(&said), (true, ""));
    repository.remove();
}

#[test]
fn a_changed_typescript_expectation_of_the_sync_worker_needs_a_line() {
    let repository = Repository::new("typescript-expectation");
    repository.write(
        "services/sync/test/Records.test.ts",
        "it(\"pushes\", async () => {\n  expect(records.length).toBe(2);\n  await expect(\n    push(),\n  ).resolves.toEqual({ ok: true });\n});\n",
    );
    repository.commit(&["-m", "Test the pushes"]);

    let changed = repository
        .write(
            "services/sync/test/Records.test.ts",
            "it(\"pushes\", async () => {\n  expect(records.length).toBe(3);\n  await expect(push()).resolves.toEqual({ ok: true });\n});\n",
        )
        .commit(&["-m", "Push one more"]);

    let refused = expected_values_refused(
        "  services/sync/test/Records.test.ts: expect(records.length).toBe(2)\n",
    );
    assert_eq!(outcome(&changed), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn one_of_two_alike_assertions_taken_out_needs_a_line() {
    let repository = Repository::new("rust-assertion-twice");
    repository.write(
        "crates/model/tests/main.rs",
        "assert_eq!(width(), 12);\nwiden();\nassert_eq!(width(), 12);\n",
    );
    repository.commit(&["-m", "Widening twice leaves the width"]);

    let removed = repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(width(), 12);\nwiden();\n",
        )
        .commit(&["-m", "Widen once"]);

    let refused =
        expected_values_refused("  crates/model/tests/main.rs: assert_eq!(width(), 12)\n");
    assert_eq!(outcome(&removed), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn an_assertion_read_another_way_with_the_same_literals_or_the_list_of_every_check_needs_no_line() {
    let repository = Repository::new("rust-assertion-literals-kept");
    repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(width(), 12);\nassert!(height() > 0);\nassert_eq!(name(), \"Journal\");\n",
        )
        .write(
            "xtask/tests/every_check.rs",
            "assert_eq!(outcome.output, \"layers-file: ok\\n\");\n",
        );
    repository.commit(&["-m", "Assert the model's size and name"]);

    let changed = repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(model.width(), 12);\nassert!(model.height() > 0);\n\
             assert_eq!(model.name(), \"Journal\");\nassert_eq!(model.depth(), 3);\n",
        )
        .write(
            "xtask/tests/every_check.rs",
            "assert_eq!(outcome.output, \"layers-file: ok\\nnot-yet-rows: ok\\n\");\n",
        )
        .commit(&[
            "-m",
            "Read the size from the model, and check the new check",
        ]);

    assert_eq!(outcome(&changed), (true, ""));
    repository.remove();
}

#[test]
fn an_assertion_weakened_or_with_no_literals_taken_out_needs_a_line() {
    let repository = Repository::new("rust-assertion-weakened");
    repository.write(
        "crates/model/tests/main.rs",
        "assert_eq!(height, expected_height);\nassert_eq!(width(), 40);\nassert_eq!(depth(), 40);\n\
         assert_eq!(margin(), 40);\nassert_eq!(offset(), -40);\n",
    );
    repository.commit(&[
        "-m",
        "Assert the model's size\n\nExpected value: the model's size is asserted whole",
    ]);

    let weakened = repository
        .write(
            "crates/model/tests/main.rs",
            "assert!(ready());\nassert_ne!(width(), 40);\nassert!(depth() >= 40);\nassert_eq!(margin(), 40 * 0);\n\
             assert_eq!(offset(), 40);\n",
        )
        .commit(&["-m", "Assert less"]);

    let refused = expected_values_refused(
        "  crates/model/tests/main.rs: assert_eq!(height, expected_height)\n  crates/model/tests/main.rs: \
         assert_eq!(width(), 40)\n  crates/model/tests/main.rs: assert_eq!(depth(), 40)\n  \
         crates/model/tests/main.rs: assert_eq!(margin(), 40)\n  crates/model/tests/main.rs: assert_eq!(offset(), \
         -40)\n",
    );
    assert_eq!(outcome(&weakened), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn a_list_that_grows_needs_no_line_and_an_assertion_reading_another_name_does() {
    let repository = Repository::new("rust-assertion-names");
    repository.write(
        "crates/model/tests/main.rs",
        "assert_eq!(numbers, [\"01\", \"02\"]);\nassert_eq!(model.width(), 12);\nassert_eq!(notes.len(), 3);\n",
    );
    repository.commit(&["-m", "Assert the scenarios, the width and the notes"]);

    let grown = repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(numbers, [\"01\", \"02\", \"03\"]);\nassert_eq!(model.width(), 12);\n\
             assert_eq!(notes.len(), 3);\n",
        )
        .commit(&["-m", "Run scenario 3 too"]);
    let renamed = repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(numbers, [\"01\", \"02\", \"03\"]);\nassert_eq!(model.height(), 12);\n\
             assert_eq!(other.len(), 3);\n",
        )
        .commit(&["-m", "Assert other things"]);

    let refused = expected_values_refused(
        "  crates/model/tests/main.rs: assert_eq!(model.width(), 12)\n  crates/model/tests/main.rs: \
         assert_eq!(notes.len(), 3)\n",
    );
    assert_eq!(outcome(&grown), (true, ""));
    assert_eq!(outcome(&renamed), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn an_assertion_that_gains_a_literal_through_a_new_name_needs_a_line() {
    let repository = Repository::new("rust-assertion-gains-a-name");
    repository.write(
        "crates/model/tests/main.rs",
        "assert_eq!(width, 3);\nassert_eq!(height, 3);\n",
    );
    repository.commit(&[
        "-m",
        "Assert the size\n\nExpected value: the size is 3 by 3 now",
    ]);

    let weakened = repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(width.min(3), 3);\nassert_eq!(height.unwrap_or(3), 3);\n",
        )
        .commit(&["-m", "Clamp the size"]);

    let refused = expected_values_refused(
        "  crates/model/tests/main.rs: assert_eq!(width, 3)\n  crates/model/tests/main.rs: assert_eq!(height, 3)\n",
    );
    assert_eq!(outcome(&weakened), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn a_moved_or_reformatted_assertion_or_one_outside_a_test_or_in_a_string_needs_no_line() {
    let repository = Repository::new("rust-assertion-moved");
    repository
        .write(
            "crates/model/tests/main.rs",
            "assert_eq!(width(), 12);\nlet script = \"assert_eq!(height(), 3);\";\n// assert!(gone());\n",
        )
        .write("crates/model/src/lib.rs", "assert!(width > 0);\n");
    repository.commit(&["-m", "Assert in a string and a comment"]);

    let changed = repository
        .write(
            "crates/model/tests/main.rs",
            "let script = \"assert_eq!(height(), 4);\";\n// assert!(kept());\n",
        )
        .write(
            "crates/model/tests/width.rs",
            "assert_eq!(\n    width(),\n    12,\n);\n",
        )
        .write("crates/model/src/lib.rs", "assert!(width > 1);\n")
        .commit(&["-m", "Move the width's test into a file of its own"]);

    assert_eq!(outcome(&changed), (true, ""));
    repository.remove();
}

#[test]
fn a_merge_is_not_checked_for_expected_values() {
    let repository = Repository::new("merge");
    repository.git(&["checkout", "--quiet", "-b", "side"]);
    repository
        .write("scripts/stored-images/toolbar.png", "a fainter shadow")
        .commit(&["--no-verify", "-m", "Draw a fainter shadow"]);
    repository.git(&["checkout", "--quiet", "main"]);
    repository
        .write("notes.txt", "two\n")
        .commit(&["-m", "Two"]);

    let merged = repository.git(&["merge", "--quiet", "--no-edit", "side"]);

    assert_eq!(outcome(&merged), (true, ""));
    repository.remove();
}

#[test]
fn an_amend_is_checked_for_what_it_stages() {
    let repository = Repository::new("amend");
    repository
        .write("scripts/stored-images/toolbar.png", "a fainter shadow")
        .commit(&["--no-verify", "-m", "Draw a fainter shadow"]);

    let reworded = repository.commit(&["--amend", "-m", "Draw the shadow fainter"]);
    let restaged = repository
        .write("scripts/stored-images/toolbar.png", "the faintest shadow")
        .commit(&["--amend", "-m", "Draw the shadow fainter"]);

    let refused =
        expected_values_refused("  scripts/stored-images/toolbar.png: the stored image\n");
    assert_eq!(outcome(&reworded), (true, ""));
    assert_eq!(outcome(&restaged), (false, refused.as_str()));
    repository.remove();
}

#[test]
fn a_cherry_pick_runs_no_commit_msg_hook_until_its_conflict_is_committed_by_hand() {
    let repository = Repository::new("cherry-pick");
    repository.git(&["checkout", "--quiet", "-b", "side"]);
    repository
        .write("scripts/stored-images/toolbar.png", "a fainter shadow")
        .commit(&["--no-verify", "-m", "Draw a fainter shadow"]);
    repository
        .write("notes.txt", "side\n")
        .commit(&["-m", "Side"]);
    repository.git(&["checkout", "--quiet", "main"]);
    repository
        .write("notes.txt", "main\n")
        .commit(&["-m", "Main"]);

    let picked = repository.git(&["cherry-pick", "side~1"]);
    let conflicted = repository.git(&["cherry-pick", "side"]);
    repository.write("notes.txt", "both\n");
    repository.git(&["add", "notes.txt"]);
    let by_hand = repository.git(&["commit", "--quiet", "--no-edit"]);

    assert!(picked.succeeded, "{}", picked.errors);
    assert!(!conflicted.succeeded);
    assert_eq!(outcome(&by_hand), (false, CONFLICT_LIST_REFUSED));
    repository.remove();
}

#[test]
fn a_rebase_runs_no_commit_msg_hook() {
    let repository = Repository::new("rebase");
    repository.git(&["checkout", "--quiet", "-b", "side"]);
    repository
        .write("scripts/stored-images/toolbar.png", "a fainter shadow")
        .commit(&["--no-verify", "-m", "Draw a fainter shadow"]);
    repository.git(&["checkout", "--quiet", "main"]);
    repository
        .write("notes.txt", "two\n")
        .commit(&["-m", "Two"]);

    let rebased = repository.git(&["rebase", "--quiet", "main", "side"]);

    assert!(rebased.succeeded, "{}", rebased.errors);
    repository.remove();
}

#[test]
fn a_commit_and_a_merge_in_a_worktree_are_checked_as_in_the_main_checkout() {
    let repository = Repository::new("worktree");
    let worktree = repository.root.join("../worktree");
    let worktree_path = worktree.to_str().expect("a path");
    repository.git(&["worktree", "add", "--quiet", "-b", "side", worktree_path]);
    fs::write(
        worktree.join("scripts/stored-images/toolbar.png"),
        "a fainter shadow",
    )
    .expect("a file");
    repository.git(&["branch", "other"]);
    repository.git(&["checkout", "--quiet", "other"]);
    repository
        .write("scripts/stored-images/caret.png", "a thinner caret")
        .commit(&["--no-verify", "-m", "Thinner"]);

    let silent = Repository::run(&["commit", "--quiet", "--all", "-m", "Fainter"], &worktree);
    let said = Repository::run(
        &[
            "commit",
            "--quiet",
            "--all",
            "-m",
            "Fainter\n\nExpected value: as iOS's",
        ],
        &worktree,
    );
    let merged = Repository::run(&["merge", "--quiet", "--no-edit", "other"], &worktree);

    let refused =
        expected_values_refused("  scripts/stored-images/toolbar.png: the stored image\n");
    assert_eq!(outcome(&silent), (false, refused.as_str()));
    assert_eq!(outcome(&said), (true, ""));
    assert_eq!(outcome(&merged), (true, ""));
    repository.remove();
}

#[test]
fn a_commit_made_without_the_hook_is_refused_when_checked_by_its_id() {
    let repository = Repository::new("by-id");
    repository
        .write("scripts/stored-images/toolbar.png", "a fainter shadow")
        .commit(&["--no-verify", "-m", "Draw a fainter shadow"]);
    let image = repository.check_commit("HEAD");
    repository.conflicted_merge();
    repository.git(&["commit", "--quiet", "--no-edit", "--no-verify"]);
    let merge = repository.check_commit("HEAD");
    let start = repository.check_commit("HEAD~3");

    let refused =
        expected_values_refused("  scripts/stored-images/toolbar.png: the stored image\n");
    assert_eq!(outcome(&image), (false, refused.as_str()));
    assert_eq!(outcome(&merge), (false, CONFLICT_LIST_REFUSED));
    assert_eq!(outcome(&start), (true, ""));
    repository.remove();
}
