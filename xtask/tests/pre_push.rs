use crate::git_environment::in_folder_repository;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const STAND_IN_LIVETREE: &str = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/../livetree-runs\"\n\
                                 case \"$*\" in *touches-sync) cat >/dev/null; echo no ;; esac\n";

struct Push {
    succeeded: bool,
    errors: String,
    livetree_runs: String,
}

fn hooks_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../.githooks")
}

fn scratch(name: &str) -> PathBuf {
    let folder = crate::scratch::test_folder(&format!("pre-push-{name}"));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("bin")).expect("a scratch folder");
    let livetree = folder.join("bin/livetree");
    fs::write(&livetree, STAND_IN_LIVETREE).expect("a stand-in livetree");
    fs::set_permissions(&livetree, fs::Permissions::from_mode(0o755))
        .expect("an executable stand-in");
    folder
}

fn git_command(folder: &Path, arguments: &[&str]) -> Command {
    let path = format!(
        "{}:{}",
        folder
            .parent()
            .expect("the scratch folder")
            .join("bin")
            .display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = Command::new("git");
    in_folder_repository(&mut command)
        .args(arguments)
        .current_dir(folder)
        .env("PATH", path)
        .env_remove("NOTEBOOK_PUSH_REPLACES_REMOTE")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Pre-push test")
        .env("GIT_AUTHOR_EMAIL", "pre-push@example.com")
        .env("GIT_AUTHOR_DATE", "2026-12-01T12:00:00Z")
        .env("GIT_COMMITTER_NAME", "Pre-push test")
        .env("GIT_COMMITTER_EMAIL", "pre-push@example.com")
        .env("GIT_COMMITTER_DATE", "2026-12-01T12:00:00Z");
    command
}

fn git(folder: &Path, arguments: &[&str]) -> Output {
    let output = git_command(folder, arguments).output().expect("git runs");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn commit_file(work: &Path, path: &str, text: &str) {
    let file = work.join(path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the file's folder");
    fs::write(file, text).expect("the file");
    git(work, &["add", path]);
    git(work, &["commit", "--quiet", "--no-verify", "-m", path]);
}

fn remote_and_clones(folder: &Path) -> (PathBuf, PathBuf) {
    git(
        folder,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            "remote.git",
        ],
    );
    git(
        folder,
        &["init", "--quiet", "--initial-branch=main", "work"],
    );
    let work = folder.join("work");
    let hooks = hooks_folder();
    git(
        &work,
        &["config", "core.hooksPath", hooks.to_str().expect("a path")],
    );
    git(&work, &["remote", "add", "origin", "../remote.git"]);
    commit_file(&work, "README.md", "Notebook\n");
    git(&work, &["push", "--quiet", "--no-verify", "origin", "main"]);
    git(folder, &["clone", "--quiet", "remote.git", "other"]);
    (work, folder.join("other"))
}

fn push(work: &Path, branches: &[&str]) -> Push {
    push_with(work, &[], branches)
}

fn push_with(work: &Path, environment: &[(&str, &str)], arguments: &[&str]) -> Push {
    let mut push_arguments = vec!["push", "--quiet", "origin"];
    push_arguments.extend(arguments);
    let output = git_command(work, &push_arguments)
        .envs(environment.iter().copied())
        .output()
        .expect("git runs");
    let runs = work
        .parent()
        .expect("the scratch folder")
        .join("livetree-runs");
    Push {
        succeeded: output.status.success(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
        livetree_runs: fs::read_to_string(runs).unwrap_or_default(),
    }
}

fn hook_lines(errors: &str) -> Vec<&str> {
    errors
        .lines()
        .take_while(|line| !line.starts_with("error:"))
        .collect()
}

#[test]
fn a_push_behind_the_remote_is_refused_before_any_task_runs() {
    let folder = scratch("behind");
    let (work, other) = remote_and_clones(&folder);
    commit_file(&other, "notes.md", "Pushed from elsewhere\n");
    git(
        &other,
        &["push", "--quiet", "--no-verify", "origin", "main"],
    );
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );

    let refused = push(&work, &["main"]);

    assert!(!refused.succeeded);
    assert_eq!(
        hook_lines(&refused.errors),
        [
            "pre-push: main on ../remote.git is at 72837b8, which the commit being",
            "pushed does not contain, so the push would be refused as not a fast-forward after the checks ran.",
            "Bring it in first, with git pull --rebase or a merge of main, and push again; to replace it on",
            "purpose, as with a force-push of a rebased branch, push with NOTEBOOK_PUSH_REPLACES_REMOTE=1",
        ]
    );
    assert_eq!(refused.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_with_one_branch_behind_runs_no_task_for_the_other() {
    let folder = scratch("one-behind");
    let (work, other) = remote_and_clones(&folder);
    git(&other, &["switch", "--quiet", "-c", "phase-1"]);
    commit_file(&other, "notes.md", "Pushed from elsewhere\n");
    git(
        &other,
        &["push", "--quiet", "--no-verify", "origin", "phase-1"],
    );
    git(&work, &["branch", "phase-1", "main"]);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );

    let refused = push(&work, &["main", "phase-1"]);

    assert!(!refused.succeeded);
    assert_eq!(
        hook_lines(&refused.errors)[0],
        "pre-push: phase-1 on ../remote.git is at 72837b8, which the commit being"
    );
    assert_eq!(refused.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_that_lands_runs_verify_drive_and_end_to_end_then_asks_whether_it_touches_sync() {
    let folder = scratch("lands");
    let (work, _other) = remote_and_clones(&folder);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );

    let pushed = push(&work, &["main"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(
        pushed.livetree_runs,
        "task verify\ntask drive\ntask end-to-end\ntask -- cargo xtask touches-sync\n"
    );
    let remote_main = git(&folder.join("remote.git"), &["rev-parse", "main"]).stdout;
    let work_main = git(&work, &["rev-parse", "main"]).stdout;
    assert_eq!(remote_main, work_main);
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_new_phase_branch_has_no_remote_tip_and_is_checked() {
    let folder = scratch("new-branch");
    let (work, _other) = remote_and_clones(&folder);
    git(&work, &["switch", "--quiet", "-c", "phase-2"]);
    commit_file(&work, "docs/notes.md", "A plan\n");

    let pushed = push(&work, &["phase-2"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(pushed.livetree_runs, "task check -- --docs\n");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

const MESSAGE_REFUSED: &str = "message is refused above; reword it with git rebase and push again";

fn commit_with_message(work: &Path, path: &str, message: &str) {
    let file = work.join(path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the file's folder");
    fs::write(file, "pub struct Note;\n").expect("the file");
    git(work, &["add", "."]);
    git(
        work,
        &[
            "commit",
            "--quiet",
            "--no-verify",
            "--cleanup=verbatim",
            "-m",
            message,
        ],
    );
}

#[test]
fn a_conflicted_merge_committed_with_no_edit_is_refused_before_any_task_runs() {
    let folder = scratch("conflicted-merge");
    let (work, _other) = remote_and_clones(&folder);
    git(&work, &["switch", "--quiet", "-c", "ticket"]);
    commit_file(&work, "notes.txt", "From the ticket\n");
    git(&work, &["switch", "--quiet", "main"]);
    commit_file(&work, "notes.txt", "From main\n");
    let merging = git_command(&work, &["merge", "--quiet", "ticket"])
        .output()
        .expect("git runs");
    assert!(!merging.status.success(), "the merge conflicts");
    fs::write(work.join("notes.txt"), "From both\n").expect("the resolved file");
    git(&work, &["add", "notes.txt"]);
    git(&work, &["commit", "--quiet", "--no-verify", "--no-edit"]);

    let refused = push(&work, &["main"]);

    assert!(!refused.succeeded);
    assert_eq!(
        hook_lines(&refused.errors),
        [
            "commit-msg: the message holds git's list of conflicted files (a line \"Conflicts:\" and the paths \
             under it); delete the list",
            &format!(
                "pre-push: commit {} was made without the commit-msg hook and its",
                short_head(&work)
            ),
            MESSAGE_REFUSED,
        ]
    );
    assert_eq!(refused.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn short_head(work: &Path) -> String {
    String::from_utf8(git(work, &["rev-parse", "--short", "HEAD"]).stdout)
        .expect("a commit name")
        .trim()
        .to_owned()
}

#[test]
fn a_commit_pushed_first_without_the_hook_is_checked_when_a_phase_branch_brings_it() {
    let folder = scratch("ticket-then-phase");
    let (work, _other) = remote_and_clones(&folder);
    git(&work, &["switch", "--quiet", "-c", "ticket"]);
    commit_with_message(
        &work,
        "crates/notebook-model/src/lib.rs",
        "Add the note\n\nConflicts:\n\tcrates/notebook-model/src/lib.rs\n",
    );
    git(
        &work,
        &["push", "--quiet", "--no-verify", "origin", "ticket"],
    );
    git(
        &work,
        &["switch", "--quiet", "-c", "phase-4-notes", "ticket"],
    );

    let refused = push(&work, &["phase-4-notes"]);

    assert!(!refused.succeeded);
    assert_eq!(
        hook_lines(&refused.errors).last().copied(),
        Some(MESSAGE_REFUSED)
    );
    assert_eq!(refused.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn rebased_phase_branch(folder: &Path) -> PathBuf {
    let (work, other) = remote_and_clones(folder);
    git(&work, &["switch", "--quiet", "-c", "phase-4-notes"]);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );
    git(
        &work,
        &["push", "--quiet", "--no-verify", "origin", "phase-4-notes"],
    );
    commit_file(
        &other,
        "crates/notebook-view/src/lib.rs",
        "pub struct View;\n",
    );
    git(
        &other,
        &["push", "--quiet", "--no-verify", "origin", "main"],
    );
    git(&work, &["fetch", "--quiet", "origin"]);
    git(&work, &["rebase", "--quiet", "origin/main"]);
    work
}

#[test]
fn a_force_push_of_a_rebased_phase_branch_runs_the_other_checks_when_told_it_replaces_the_remote() {
    let folder = scratch("replaces-remote");
    let work = rebased_phase_branch(&folder);

    let refused = push_with(&work, &[], &["--force", "phase-4-notes"]);
    let pushed = push_with(
        &work,
        &[("NOTEBOOK_PUSH_REPLACES_REMOTE", "1")],
        &["--force", "phase-4-notes"],
    );

    assert!(!refused.succeeded);
    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(
        pushed.livetree_runs,
        "task verify\ntask drive\ntask end-to-end\ntask -- cargo xtask touches-sync\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_told_it_replaces_the_remote_still_checks_commit_messages() {
    let folder = scratch("replaces-remote-message");
    let work = rebased_phase_branch(&folder);
    commit_with_message(
        &work,
        "crates/notebook-model/src/note.rs",
        "Add the note\n\nConflicts:\n\tcrates/notebook-model/src/note.rs\n",
    );

    let refused = push_with(
        &work,
        &[("NOTEBOOK_PUSH_REPLACES_REMOTE", "1")],
        &["--force", "phase-4-notes"],
    );

    assert!(!refused.succeeded);
    assert_eq!(
        hook_lines(&refused.errors).last().copied(),
        Some(MESSAGE_REFUSED)
    );
    assert_eq!(refused.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_of_any_branch_runs_verify_drive_and_end_to_end() {
    let folder = scratch("any-branch");
    let (work, _other) = remote_and_clones(&folder);
    git(&work, &["switch", "--quiet", "-c", "crate-review-fixes"]);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );

    let pushed = push(&work, &["crate-review-fixes"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(
        pushed.livetree_runs,
        "task verify\ntask drive\ntask end-to-end\ntask -- cargo xtask touches-sync\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_of_a_tag_runs_no_task() {
    let folder = scratch("tag");
    let (work, _other) = remote_and_clones(&folder);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );
    git(&work, &["tag", "first-note"]);

    let pushed = push(&work, &["first-note"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(pushed.livetree_runs, "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn head_of(work: &Path) -> String {
    String::from_utf8(git(work, &["rev-parse", "HEAD"]).stdout).expect("a commit name")
}

#[test]
fn a_push_of_only_markdown_on_a_verified_base_records_its_commit_as_verified() {
    let folder = scratch("markdown-verified");
    let (work, _other) = remote_and_clones(&folder);
    fs::write(work.join(".git/notebook-verified-heads"), head_of(&work)).expect("main is verified");
    git(&work, &["switch", "--quiet", "-c", "docs-fix"]);
    commit_file(&work, "docs/notes.md", "A plan\n");
    let pushed_commit = head_of(&work);
    let main_commit =
        String::from_utf8(git(&work, &["rev-parse", "main"]).stdout).expect("a commit name");

    let pushed = push(&work, &["docs-fix"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(pushed.livetree_runs, "task check -- --docs\n");
    assert_eq!(
        fs::read_to_string(work.join(".git/notebook-verified-heads")).expect("the verified heads"),
        format!("{main_commit}{pushed_commit}")
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_push_of_only_markdown_on_a_base_never_verified_records_nothing() {
    let folder = scratch("markdown-unverified-base");
    let (work, _other) = remote_and_clones(&folder);
    git(&work, &["switch", "--quiet", "-c", "ticket"]);
    commit_file(
        &work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );
    git(
        &work,
        &["push", "--quiet", "--no-verify", "origin", "ticket"],
    );
    commit_file(&work, "docs/notes.md", "A plan\n");

    let pushed = push(&work, &["ticket"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(pushed.livetree_runs, "task check -- --docs\n");
    assert!(!work.join(".git/notebook-verified-heads").exists());
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_new_branch_adding_markdown_on_unchecked_code_runs_verify_and_records_nothing() {
    let folder = scratch("markdown-on-unchecked-branch");
    let (work, _other) = remote_and_clones(&folder);
    fs::write(work.join(".git/notebook-verified-heads"), head_of(&work)).expect("main is verified");
    git(&work, &["switch", "--quiet", "-c", "other"]);
    commit_file(
        &work,
        "crates/notebook-model/src/a.rs",
        "pub struct Note;\n",
    );
    git(
        &work,
        &["push", "--quiet", "--no-verify", "origin", "other"],
    );
    git(&work, &["switch", "--quiet", "-c", "bar"]);
    commit_file(&work, "docs/n.md", "A note\n");

    let pushed = push(&work, &["bar"]);

    assert!(pushed.succeeded, "{}", pushed.errors);
    assert_eq!(
        pushed.livetree_runs,
        "task verify\ntask drive\ntask end-to-end\ntask -- cargo xtask touches-sync\n"
    );
    assert_eq!(
        fs::read_to_string(work.join(".git/notebook-verified-heads")).expect("the verified heads"),
        String::from_utf8(git(&work, &["rev-parse", "main"]).stdout).expect("a commit name")
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
