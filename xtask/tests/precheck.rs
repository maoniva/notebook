use crate::git_environment::in_folder_repository;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const STAND_IN_CARGO: &str = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/../cargo-runs\"\n\
                              if [ \"$*\" = 'xtask check --quick' ] && [ -f \"$(dirname \"$0\")/../checks-fail\" ]; \
                              then\n  echo 'Checking 27 rules'\n  echo 'comments: passed'\n\
                              echo 'rule 3: crates/notebook-model/src/lib.rs:1 a comment the check does not allow'\n\
                              echo '  first line after'\n  echo '  second line after'\n  echo '  third line after'\n\
                              echo '  fourth line after'\n  echo '  fifth line after'\n  echo 'layer-order: passed'\n\
                              exit 1\nfi\n";

struct Precheck {
    succeeded: bool,
    printed: String,
    errors: String,
    cargo_runs: String,
}

fn scratch(name: &str) -> PathBuf {
    let folder = crate::scratch::test_folder(&format!("precheck-{name}"));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("bin")).expect("a scratch folder");
    let cargo = folder.join("bin/cargo");
    fs::write(&cargo, STAND_IN_CARGO).expect("a stand-in cargo");
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).expect("an executable stand-in");
    folder
}

fn git(work: &Path, arguments: &[&str]) {
    let output = in_folder_repository(&mut Command::new("git"))
        .args(arguments)
        .current_dir(work)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Precheck test")
        .env("GIT_AUTHOR_EMAIL", "precheck@example.com")
        .env("GIT_AUTHOR_DATE", "2026-12-01T12:00:00Z")
        .env("GIT_COMMITTER_NAME", "Precheck test")
        .env("GIT_COMMITTER_EMAIL", "precheck@example.com")
        .env("GIT_COMMITTER_DATE", "2026-12-01T12:00:00Z")
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write_file(work: &Path, path: &str, text: &str) {
    let file = work.join(path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the file's folder");
    fs::write(file, text).expect("the file");
}

fn commit_file(work: &Path, path: &str, text: &str) {
    write_file(work, path, text);
    git(work, &["add", path]);
    git(work, &["commit", "--quiet", "--no-verify", "-m", path]);
}

fn crate_manifest(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\n")
}

fn workspace(folder: &Path) -> PathBuf {
    let work = folder.join("work");
    fs::create_dir_all(work.join("tools")).expect("the tools folder");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/precheck.sh"),
        work.join("tools/precheck.sh"),
    )
    .expect("a copy of precheck");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/check-commit-message.py"),
        work.join("tools/check-commit-message.py"),
    )
    .expect("a copy of the check of commit messages");
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    write_file(&work, ".gitignore", "target/\n");
    write_file(&work, "Cargo.toml", "[workspace]\n");
    write_file(
        &work,
        "crates/notebook-model/Cargo.toml",
        &crate_manifest("notebook-model"),
    );
    write_file(
        &work,
        "crates/notebook-view/Cargo.toml",
        &crate_manifest("notebook-view"),
    );
    write_file(
        &work,
        "crates/host-linux/Cargo.toml",
        &crate_manifest("host-linux"),
    );
    git(&work, &["add", "."]);
    git(
        &work,
        &["commit", "--quiet", "--no-verify", "-m", "A workspace"],
    );
    work
}

fn precheck(work: &Path, arguments: &[&str]) -> Precheck {
    let folder = work.parent().expect("the scratch folder");
    let path = format!(
        "{}:{}",
        folder.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output: Output = in_folder_repository(&mut Command::new("sh"))
        .arg("tools/precheck.sh")
        .args(arguments)
        .current_dir(work)
        .env("PATH", path)
        .output()
        .expect("precheck runs");
    Precheck {
        succeeded: output.status.success(),
        printed: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
        cargo_runs: fs::read_to_string(folder.join("cargo-runs")).unwrap_or_default(),
    }
}

fn integration_and_ticket_branches(work: &Path) {
    git(work, &["switch", "--quiet", "-c", "integration"]);
    commit_file(
        work,
        "crates/notebook-model/src/lib.rs",
        "pub struct Note;\n",
    );
    git(work, &["switch", "--quiet", "-c", "ticket"]);
    commit_file(
        work,
        "crates/notebook-view/src/lib.rs",
        "pub struct View;\n",
    );
}

#[test]
fn a_base_named_before_the_crates_is_the_ref_clippy_diffs_against() {
    let folder = scratch("base");
    let work = workspace(&folder);
    integration_and_ticket_branches(&work);

    let checked = precheck(&work, &["--base", "integration"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert_eq!(
        checked.cargo_runs,
        "fmt --all --check\nxtask check --quick\n\
         clippy --locked --keep-going --all-targets -p notebook-view -- -D warnings\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_base_named_among_the_crates_is_not_passed_to_clippy() {
    let folder = scratch("base-among-crates");
    let work = workspace(&folder);
    integration_and_ticket_branches(&work);

    let checked = precheck(&work, &["-p", "notebook-model", "--base", "integration"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert_eq!(
        checked.cargo_runs,
        "fmt --all --check\nxtask check --quick\n\
         clippy --locked --keep-going --all-targets -p notebook-model -- -D warnings\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_change_to_a_host_crate_also_checks_the_platforms() {
    let folder = scratch("host-crate");
    let work = workspace(&folder);
    git(&work, &["switch", "--quiet", "-c", "ticket"]);
    write_file(
        &work,
        "crates/host-linux/src/lib.rs",
        "pub struct Window;\n",
    );

    let checked = precheck(&work, &["--base", "main"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert_eq!(
        checked.cargo_runs,
        "fmt --all --check\nxtask check --quick\n\
         clippy --locked --keep-going --all-targets -p host-linux -- -D warnings\nxtask check platforms\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_change_to_the_workspace_lints_checks_the_whole_workspace_and_the_platforms() {
    let folder = scratch("workspace-lints");
    let work = workspace(&folder);
    commit_file(&work, "clippy.toml", "too-many-arguments-threshold = 5\n");

    let checked = precheck(&work, &["--base", "main~1"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert_eq!(
        checked.cargo_runs,
        "fmt --all --check\nxtask check --quick\n\
         clippy --locked --keep-going --all-targets --workspace -- -D warnings\nxtask check platforms\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_failed_step_prints_its_problem_lines_and_its_log_at_the_end() {
    let folder = scratch("failed-step");
    let work = workspace(&folder);
    fs::write(folder.join("checks-fail"), "").expect("the stand-in's switch");

    let checked = precheck(&work, &["-p", "notebook-model"]);

    assert!(!checked.succeeded);
    let report: Vec<&str> = checked
        .errors
        .lines()
        .skip_while(|line| !line.starts_with("precheck: the checks that read the source failed"))
        .collect();
    assert_eq!(
        report,
        [
            "precheck: the checks that read the source failed; its full output is in \
             target/precheck/the-checks-that-read-the-source.log",
            "rule 3: crates/notebook-model/src/lib.rs:1 a comment the check does not allow",
            "  first line after",
            "  second line after",
            "  third line after",
            "  fourth line after",
            "precheck: failed: the checks that read the source",
        ]
    );
    assert!(!checked.printed.contains("comments: passed"));
    let log = fs::read_to_string(work.join("target/precheck/the-checks-that-read-the-source.log"))
        .expect("the step's log");
    assert!(log.contains("layer-order: passed"));
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_base_written_with_an_equals_sign_is_the_ref_clippy_diffs_against() {
    let folder = scratch("base-equals");
    let work = workspace(&folder);
    integration_and_ticket_branches(&work);

    let checked = precheck(&work, &["--base=integration"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert_eq!(
        checked.cargo_runs,
        "fmt --all --check\nxtask check --quick\n\
         clippy --locked --keep-going --all-targets -p notebook-view -- -D warnings\n"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

const SCRIPT: &str = "crates/notebook-test-support/scripts/opens.script";

fn workspace_with_a_script(folder: &Path) -> PathBuf {
    let work = workspace(folder);
    commit_file(&work, SCRIPT, "refresh\nexpect caret\n");
    work
}

#[test]
fn a_named_base_refuses_a_commit_whose_message_does_not_say_why_an_expectation_changed() {
    let folder = scratch("commit-message");
    let work = workspace_with_a_script(&folder);
    git(&work, &["switch", "--quiet", "-c", "ticket"]);
    write_stand_in_drive(&work, "exit 0");
    commit_file(&work, SCRIPT, "refresh\nexpect no caret\n");

    let checked = precheck(&work, &["--base", "main"]);

    assert!(!checked.succeeded);
    assert!(
        checked
            .errors
            .contains("  crates/notebook-test-support/scripts/opens.script: expect caret\n"),
        "{}",
        checked.errors
    );
    assert!(
        checked
            .errors
            .ends_with("precheck: failed: commit messages\n")
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn with_no_base_named_the_commit_messages_are_not_checked() {
    let folder = scratch("no-commit-message");
    let work = workspace(&folder);

    let checked = precheck(&work, &["-p", "notebook-model"]);

    assert!(checked.succeeded, "{}", checked.printed);
    assert!(
        !checked.printed.contains("commit messages"),
        "{}",
        checked.printed
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn write_stand_in_drive(work: &Path, shell: &str) {
    write_file(work, "tools/drive-linux.sh", shell);
}

#[test]
fn a_changed_script_is_held_to_the_count_of_scripts_drive_does_not_run() {
    let folder = scratch("scripts-not-run");
    let work = workspace(&folder);
    let drive =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/drive-linux.sh"))
            .expect("drive")
            .lines()
            .map(|line| match line.split_once('=') {
                Some(("most_not_run", _)) => "most_not_run=1",
                Some(("most_not_run_on_several_devices", _)) => "most_not_run_on_several_devices=1",
                _ => line,
            })
            .collect::<Vec<&str>>()
            .join("\n");
    commit_file(&work, "tools/drive-linux.sh", &drive);
    write_file(
        &work,
        "crates/notebook-test-support/scripts/closes.script",
        "refresh\n",
    );
    let uname = folder.join("bin/uname");
    fs::write(&uname, "#!/bin/sh\necho Linux\n").expect("a stand-in uname");
    fs::set_permissions(&uname, fs::Permissions::from_mode(0o755)).expect("an executable uname");
    let driver = work.join("target/debug/notebook-script-driver");
    write_file(
        &work,
        "target/debug/notebook-script-driver",
        "#!/bin/sh\nprintf 'not-run a\\ndriven b\\nnot-run c\\nseveral-devices d\\n'\n",
    );
    fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("an executable driver");

    let checked = precheck(&work, &["--base", "main"]);

    assert!(!checked.succeeded);
    assert!(
        checked.errors.contains(
            "error: 2 scripts are not run on this host, more than the 1 that tools/drive-linux.sh allows: raise \
             most_not_run there when the change adds scripts Linux cannot run\n"
        ),
        "{}",
        checked.errors
    );
    assert!(
        !checked.errors.contains("scripts of several devices"),
        "{}",
        checked.errors
    );
    assert!(
        checked
            .errors
            .ends_with("precheck: failed: the scripts drive does not run\n")
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
