use crate::git_environment::in_folder_repository;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const STAND_IN_CARGO: &str = "#!/bin/sh\n\
                              if [ -f \"$(dirname \"$0\")/../tests-fail\" ] && [ \"$1\" = nextest ]; then exit 1; fi\n\
                              if [ -f \"$(dirname \"$0\")/../tests-commit\" ] && [ \"$1\" = nextest ]; then\n\
                              git commit --quiet --allow-empty -m 'During verify'\nfi\n\
                              if [ -f \"$(dirname \"$0\")/../tests-edit\" ] && [ \"$1\" = nextest ]; then\n\
                              echo 'edited' > notes.txt\nfi\n";

const STAND_IN_GH: &str = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/../gh-runs\"\n\
                           case \"$*\" in\n\
                           'pr view 512 -R maoniva/notebook --json headRefOid' | \
                           'pr view https://github.com/maoniva/notebook/pull/512 -R maoniva/notebook --json headRefOid') \
                           printf '{\"headRefOid\": \"%s\"}\\n' \"$(cat \"$(dirname \"$0\")/../pull-request-head\")\" ;;\n\
                           'pr view --json headRefOid') \
                           printf '{\"headRefOid\": \"%s\"}\\n' \"$(cat \"$(dirname \"$0\")/../pull-request-head\")\" ;;\n\
                           *) echo 'GraphQL: Could not resolve to a PullRequest' >&2; exit 1 ;;\nesac\n";

struct Run {
    exit_code: i32,
    printed: String,
}

fn scratch(name: &str) -> PathBuf {
    let folder = crate::scratch::test_folder(&format!("verified-heads-{name}"));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("bin")).expect("a scratch folder");
    for (tool, text) in [("cargo", STAND_IN_CARGO), ("gh", STAND_IN_GH)] {
        let path = folder.join("bin").join(tool);
        fs::write(&path, text).expect("a stand-in");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .expect("an executable stand-in");
    }
    let work = folder.join("work");
    fs::create_dir_all(work.join("tools")).expect("the tools folder");
    for tool in ["tools/verify.sh", "tools/merge-needs-verified-head.py"] {
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(tool),
            work.join(tool),
        )
        .expect("a copy of the tool");
    }
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "Start"]);
    folder
}

fn command_in(folder: &Path, program: &str) -> Command {
    let path = format!(
        "{}:{}",
        folder.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = Command::new(program);
    in_folder_repository(&mut command)
        .current_dir(folder.join("work"))
        .env("PATH", path)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_AUTHOR_DATE", "2026-12-01T12:00:00Z")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_DATE", "2026-12-01T12:00:00Z");
    command
}

fn git(work: &Path, arguments: &[&str]) -> String {
    let output = in_folder_repository(&mut Command::new("git"))
        .args(arguments)
        .current_dir(work)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_AUTHOR_DATE", "2026-12-01T12:00:00Z")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_DATE", "2026-12-01T12:00:00Z")
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("text")
        .trim()
        .to_owned()
}

fn run(mut command: Command, input: &str) -> Run {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    child
        .stdin
        .take()
        .expect("its input")
        .write_all(input.as_bytes())
        .expect("the input is written");
    let output = child.wait_with_output().expect("the program ends");
    Run {
        exit_code: output.status.code().unwrap_or(-1),
        printed: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    }
}

fn verify(folder: &Path) -> Run {
    let mut command = command_in(folder, "sh");
    command.arg("tools/verify.sh");
    run(command, "")
}

fn verified_heads(folder: &Path) -> String {
    fs::read_to_string(folder.join("work/.git/notebook-verified-heads")).unwrap_or_default()
}

fn hook(folder: &Path, tool_call: &str) -> Run {
    let mut command = command_in(folder, "python3");
    command.arg("tools/merge-needs-verified-head.py");
    run(command, tool_call)
}

fn head(folder: &Path) -> String {
    git(&folder.join("work"), &["rev-parse", "HEAD"])
}

#[test]
fn verify_that_passes_on_a_clean_tree_records_its_head() {
    let folder = scratch("clean");

    let verified = verify(&folder);

    assert_eq!(verified.exit_code, 0, "{}", verified.printed);
    assert!(verified.printed.ends_with(&format!(
        "verify: all passed\nverify: recorded {} as verified\n",
        head(&folder)
    )));
    assert_eq!(verified_heads(&folder), format!("{}\n", head(&folder)));
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn verify_on_a_tree_with_changes_or_that_fails_records_nothing() {
    let folder = scratch("dirty");
    fs::write(folder.join("work/notes.txt"), "not committed\n").expect("a change");

    let dirty = verify(&folder);
    fs::remove_file(folder.join("work/notes.txt")).expect("the change goes");
    fs::write(folder.join("tests-fail"), "").expect("the stand-in's switch");
    let failed = verify(&folder);

    assert_eq!(dirty.exit_code, 0, "{}", dirty.printed);
    assert!(dirty.printed.ends_with(
        "verify: all passed\nverify: the worktree had changes not committed when verify started, so no commit is \
         recorded as verified\n"
    ));
    assert_eq!(failed.exit_code, 1);
    assert_eq!(verified_heads(&folder), "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn verify_during_which_head_moved_records_nothing() {
    let folder = scratch("moved");
    fs::write(folder.join("tests-commit"), "").expect("the stand-in's switch");

    let moved = verify(&folder);

    assert_eq!(moved.exit_code, 0, "{}", moved.printed);
    assert!(moved.printed.ends_with(
        "verify: all passed\nverify: HEAD moved while verify ran, so no commit is recorded as verified\n"
    ));
    assert_eq!(verified_heads(&folder), "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn verify_during_which_the_tree_was_edited_records_nothing() {
    let folder = scratch("edited");
    fs::write(folder.join("tests-edit"), "").expect("the stand-in's switch");

    let edited = verify(&folder);

    assert_eq!(edited.exit_code, 0, "{}", edited.printed);
    assert!(edited.printed.ends_with(
        "verify: all passed\nverify: the worktree changed while verify ran, so no commit is recorded as verified\n"
    ));
    assert_eq!(verified_heads(&folder), "");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn bash_call(command: &str) -> String {
    format!(
        "{{\"tool_name\": \"Bash\", \"tool_input\": {{\"command\": {}}}}}",
        serde_json::to_string(command).expect("a JSON string")
    )
}

#[test]
fn a_merge_of_a_verified_head_goes_through_and_one_not_verified_is_blocked() {
    let folder = scratch("merge");
    let verified = head(&folder);
    let unverified = "0123456789abcdef0123456789abcdef01234567";
    fs::write(folder.join("pull-request-head"), &verified).expect("the pull request's head");
    fs::write(
        folder.join("work/.git/notebook-verified-heads"),
        format!("{verified}\n"),
    )
    .expect("the verified heads");

    let named = hook(
        &folder,
        &bash_call("gh pr merge 512 -R maoniva/notebook --merge"),
    );
    let current_branch = hook(
        &folder,
        &bash_call("git fetch && gh pr merge --squash --delete-branch"),
    );
    fs::write(folder.join("pull-request-head"), unverified).expect("the pull request's new head");
    let moved = hook(&folder, &bash_call("gh pr merge 512 --merge"));

    assert_eq!((named.exit_code, named.printed.as_str()), (0, ""));
    assert_eq!(
        (current_branch.exit_code, current_branch.printed.as_str()),
        (0, "")
    );
    assert_eq!(
        (moved.exit_code, moved.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: verify has not passed on 0123456789abcdef0123456789abcdef01234567; run \
             livetree task verify on that commit, with nothing uncommitted, and merge again\n"
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_merge_whose_pull_request_cannot_be_read_is_blocked_and_help_and_other_commands_go_through() {
    let folder = scratch("unreadable");

    let unreadable = hook(&folder, &bash_call("gh pr merge 999 --merge"));
    let help = hook(&folder, &bash_call("gh pr merge --help"));
    let other = hook(&folder, &bash_call("gh pr view 512 --json title"));

    assert_eq!(
        (unreadable.exit_code, unreadable.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: cannot read the head of pull request 999 (GraphQL: Could not resolve to a \
             PullRequest), so the merge is refused until it can be\n"
        )
    );
    assert_eq!((help.exit_code, help.printed.as_str()), (0, ""));
    assert_eq!((other.exit_code, other.printed.as_str()), (0, ""));
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn the_merge_tool_of_t3_code_is_checked_by_its_expected_head() {
    let folder = scratch("merge-tool");
    let verified = head(&folder);
    fs::write(
        folder.join("work/.git/notebook-verified-heads"),
        format!("{verified}\n"),
    )
    .expect("the verified heads");
    let call = |sha: &str, stack: bool| {
        format!(
            "{{\"tool_name\": \"mcp__t3-code__pull_request_merge\", \"tool_input\": {{\"number\": 512, \
             \"expectedHeadSha\": \"{sha}\", \"method\": \"merge\", \"stack\": {stack}}}}}"
        )
    };

    let verified_merge = hook(&folder, &call(&verified, false));
    let unverified_merge = hook(
        &folder,
        &call("fedcba9876543210fedcba9876543210fedcba98", false),
    );
    let stack_merge = hook(&folder, &call(&verified, true));

    assert_eq!(
        (verified_merge.exit_code, verified_merge.printed.as_str()),
        (0, "")
    );
    assert_eq!(
        (
            unverified_merge.exit_code,
            unverified_merge.printed.as_str()
        ),
        (
            2,
            "merge-needs-verified-head: verify has not passed on fedcba9876543210fedcba9876543210fedcba98; run \
             livetree task verify on that commit, with nothing uncommitted, and merge again\n"
        )
    );
    assert_eq!(
        (stack_merge.exit_code, stack_merge.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: a merge of a stack merges heads this check cannot see; merge each pull \
             request on its own\n"
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_call_the_check_cannot_follow_is_blocked_and_one_with_no_command_goes_through() {
    let folder = scratch("unfollowable");
    let missing_folder = folder.join("gone");
    let heads_file = folder.join("work/.git/notebook-verified-heads");
    fs::write(folder.join("pull-request-head"), head(&folder)).expect("the pull request's head");
    fs::write(&heads_file, format!("{}\n", head(&folder))).expect("the verified heads");
    fs::set_permissions(&heads_file, fs::Permissions::from_mode(0o000)).expect("unreadable heads");

    let list = hook(&folder, "[\"gh pr merge 512\"]");
    let no_command = hook(
        &folder,
        "{\"tool_name\": \"Bash\", \"tool_input\": {\"command\": null}}",
    );
    let unreadable_heads = hook(&folder, &bash_call("gh pr merge 512 --merge"));
    let missing_cwd = hook(
        &folder,
        &format!(
            "{{\"tool_name\": \"Bash\", \"cwd\": \"{}\", \"tool_input\": {{\"command\": \"gh pr merge 512\"}}}}",
            missing_folder.display()
        ),
    );
    fs::set_permissions(&heads_file, fs::Permissions::from_mode(0o644)).expect("readable heads");

    assert_eq!(
        (list.exit_code, list.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: the check failed (AttributeError: 'list' object has no attribute 'get'), \
             so the call is refused\n"
        )
    );
    assert_eq!((no_command.exit_code, no_command.printed.as_str()), (0, ""));
    assert_eq!(
        (unreadable_heads.exit_code, unreadable_heads.printed.as_str()),
        (
            2,
            format!(
                "merge-needs-verified-head: the check failed (PermissionError: [Errno 13] Permission denied: '{}'), \
                 so the call is refused\n",
                heads_file.display()
            )
            .as_str()
        )
    );
    assert_eq!(
        (missing_cwd.exit_code, missing_cwd.printed.as_str()),
        (
            2,
            format!(
                "merge-needs-verified-head: the check failed (FileNotFoundError: [Errno 2] No such file or \
                 directory: '{}'), so the call is refused\n",
                missing_folder.display()
            )
            .as_str()
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_merge_written_another_way_is_still_checked() {
    let folder = scratch("other-ways");
    let unverified = "0123456789abcdef0123456789abcdef01234567";
    fs::write(folder.join("pull-request-head"), unverified).expect("the pull request's head");
    let not_verified = format!(
        "merge-needs-verified-head: verify has not passed on {unverified}; run livetree task verify on that commit, \
         with nothing uncommitted, and merge again\n"
    );

    let outcomes: Vec<(i32, String)> = [
        "gh pr -R maoniva/notebook merge 512",
        "/usr/bin/gh pr merge 512",
        "command gh pr merge 512",
        "cd /var/tmp; GH_PROMPT_DISABLED=1 gh pr merge 512 --merge",
    ]
    .iter()
    .map(|command| {
        let checked = hook(&folder, &bash_call(command));
        (checked.exit_code, checked.printed)
    })
    .collect();
    let api = hook(
        &folder,
        &bash_call("gh api -X PUT repos/maoniva/notebook/pulls/512/merge"),
    );
    let other_tool = hook(
        &folder,
        "{\"tool_name\": \"mcp__github__merge_pull_request\", \"tool_input\": {\"pull_number\": 512}}",
    );

    assert_eq!(outcomes, vec![(2, not_verified); 4]);
    assert_eq!(
        (api.exit_code, api.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: gh api reaches a pull request's merge, which this check cannot follow; \
             merge with gh pr merge\n"
        )
    );
    assert_eq!(
        (other_tool.exit_code, other_tool.printed.as_str()),
        (
            2,
            "merge-needs-verified-head: mcp__github__merge_pull_request may merge, and this check knows only \
             mcp__t3-code__pull_request_merge; merge with gh pr merge\n"
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn an_auto_merge_is_blocked_even_of_a_verified_head_and_turning_one_off_goes_through() {
    let folder = scratch("auto-merge");
    let verified = head(&folder);
    fs::write(folder.join("pull-request-head"), &verified).expect("the pull request's head");
    fs::write(
        folder.join("work/.git/notebook-verified-heads"),
        format!("{verified}\n"),
    )
    .expect("the verified heads");
    let refused = "merge-needs-verified-head: an auto-merge merges whatever is pushed later, which verify has not \
                   passed on; merge the verified head without auto\n";

    let gh_auto = hook(&folder, &bash_call("gh pr merge 512 --auto --merge"));
    let gh_disable = hook(&folder, &bash_call("gh pr merge 999 --disable-auto"));
    let tool_auto = hook(
        &folder,
        &format!(
            "{{\"tool_name\": \"mcp__t3-code__pull_request_merge\", \"tool_input\": {{\"number\": 512, \
             \"expectedHeadSha\": \"{verified}\", \"auto\": true}}}}"
        ),
    );

    assert_eq!((gh_auto.exit_code, gh_auto.printed.as_str()), (2, refused));
    assert_eq!((gh_disable.exit_code, gh_disable.printed.as_str()), (0, ""));
    assert_eq!(
        (tool_auto.exit_code, tool_auto.printed.as_str()),
        (2, refused)
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn unverified_pull_request(name: &str) -> (PathBuf, String) {
    let folder = scratch(name);
    let unverified = "0123456789abcdef0123456789abcdef01234567";
    fs::write(folder.join("pull-request-head"), unverified).expect("the pull request's head");
    let refused = format!(
        "merge-needs-verified-head: verify has not passed on {unverified}; run livetree task verify on that commit, \
         with nothing uncommitted, and merge again\n"
    );
    (folder, refused)
}

fn outcome_of(folder: &Path, command: &str) -> (i32, String) {
    let checked = hook(folder, &bash_call(command));
    (checked.exit_code, checked.printed)
}

#[test]
fn a_merge_inside_backticks_is_checked() {
    let (folder, refused) = unverified_pull_request("backticks");

    let backticks = outcome_of(&folder, "echo `gh pr merge 512`");

    assert_eq!(backticks, (2, refused));
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_redirection_is_not_read_as_the_pull_request() {
    let (folder, refused) = unverified_pull_request("redirections");

    let outcomes = [
        outcome_of(&folder, "gh pr merge --squash 2>&1"),
        outcome_of(&folder, "gh pr merge --squash > merge.log"),
        outcome_of(&folder, "gh pr merge --squash 2>/dev/null"),
    ];

    assert_eq!(
        outcomes,
        [(2, refused.clone()), (2, refused.clone()), (2, refused)]
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn help_or_turning_auto_off_counts_only_as_a_flag_not_as_a_flag_s_value() {
    let (folder, refused) = unverified_pull_request("flag-values");

    let outcomes = [
        outcome_of(&folder, "gh pr merge -b --disable-auto 512"),
        outcome_of(&folder, "gh pr merge --body \"--help\" 512"),
        outcome_of(&folder, "gh pr merge 512 --disable-auto"),
    ];

    assert_eq!(
        outcomes,
        [(2, refused.clone()), (2, refused), (0, String::new())]
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn auto_given_a_value_other_than_false_is_an_auto_merge() {
    let folder = scratch("auto-value");
    let verified = head(&folder);
    fs::write(folder.join("pull-request-head"), &verified).expect("the pull request's head");
    fs::write(
        folder.join("work/.git/notebook-verified-heads"),
        format!("{verified}\n"),
    )
    .expect("the verified heads");
    let refused = "merge-needs-verified-head: an auto-merge merges whatever is pushed later, which verify has not \
                   passed on; merge the verified head without auto\n"
        .to_owned();

    let outcomes = [
        outcome_of(&folder, "gh pr merge 512 --auto=true"),
        outcome_of(&folder, "gh pr merge 512 --auto=1"),
        outcome_of(&folder, "gh pr merge 512 --auto=false"),
    ];

    assert_eq!(
        outcomes,
        [(2, refused.clone()), (2, refused), (0, String::new())]
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_merge_in_any_simple_command_is_checked_and_other_merges_of_git_go_through() {
    let (folder, refused) = unverified_pull_request("command-forms");

    let checked: Vec<(i32, String)> = [
        "git log --oneline | gh pr merge 512",
        "git status\ngh pr merge 512",
        "echo $(gh pr merge 512)",
        "env GH_PROMPT_DISABLED=1 gh pr merge 512",
        "\"gh\" pr merge 512",
        "gh pr merge https://github.com/maoniva/notebook/pull/512 --merge",
        "gh pr merge -b --disable-auto 512",
    ]
    .iter()
    .map(|command| outcome_of(&folder, command))
    .collect();
    let allowed = [
        outcome_of(&folder, "git merge origin/main"),
        outcome_of(&folder, "git log --merges --oneline"),
    ];

    assert_eq!(checked, vec![(2, refused); 7]);
    assert_eq!(allowed, [(0, String::new()), (0, String::new())]);
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn the_merge_tool_s_auto_counts_only_when_true() {
    let folder = scratch("tool-auto-values");
    let verified = head(&folder);
    fs::write(
        folder.join("work/.git/notebook-verified-heads"),
        format!("{verified}\n"),
    )
    .expect("the verified heads");
    let call = |auto: &str| {
        let checked = hook(
            &folder,
            &format!(
                "{{\"tool_name\": \"mcp__t3-code__pull_request_merge\", \"tool_input\": {{\"number\": 512, \
                 \"expectedHeadSha\": \"{verified}\", \"auto\": {auto}}}}}"
            ),
        );
        checked.exit_code
    };

    let exit_codes = [
        call("true"),
        call("\"true\""),
        call("false"),
        call("\"false\""),
        call("null"),
    ];

    assert_eq!(exit_codes, [2, 2, 0, 0, 0]);
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_redirection_is_read_at_its_own_word_and_never_inside_quotes() {
    let (folder, refused) = unverified_pull_request("redirection-words");

    let outcomes = [
        outcome_of(&folder, "gh pr merge 512 >x"),
        outcome_of(&folder, "gh pr merge >x 512"),
        outcome_of(&folder, "gh pr merge 512 5>out"),
        outcome_of(&folder, "gh pr merge --body '>' 512"),
        outcome_of(&folder, "gh pr merge 512 >x; echo 512>y"),
    ];
    let pull_requests_read = fs::read_to_string(folder.join("gh-runs")).expect("gh's runs");

    assert_eq!(
        outcomes,
        [
            (2, refused.clone()),
            (2, refused.clone()),
            (2, refused.clone()),
            (2, refused.clone()),
            (2, refused)
        ]
    );
    assert_eq!(
        pull_requests_read,
        "pr view 512 -R maoniva/notebook --json headRefOid\n".repeat(5)
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_backslash_before_a_new_line_joins_the_lines() {
    let (folder, refused) = unverified_pull_request("line-continuations");

    let outcomes = [
        outcome_of(&folder, "gh pr \\\nmerge 512"),
        outcome_of(&folder, "gh \\\npr merge 512"),
        outcome_of(&folder, "gh pr merge \\\n 512"),
    ];
    let pull_requests_read = fs::read_to_string(folder.join("gh-runs")).expect("gh's runs");

    assert_eq!(
        outcomes,
        [(2, refused.clone()), (2, refused.clone()), (2, refused)]
    );
    assert_eq!(
        pull_requests_read,
        "pr view 512 -R maoniva/notebook --json headRefOid\n".repeat(3)
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_merge_spelled_with_quotes_or_a_backslash_is_checked() {
    let (folder, refused) = unverified_pull_request("merge-spelled-apart");

    let outcomes = [
        outcome_of(&folder, "gh pr me\"\"rge 512"),
        outcome_of(&folder, "gh pr mer\\ge 512"),
    ];

    assert_eq!(outcomes, [(2, refused.clone()), (2, refused)]);
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_comment_is_not_read_and_a_hash_inside_a_word_is() {
    let (folder, refused) = unverified_pull_request("comment");

    let outcomes = [
        outcome_of(&folder, "git status # then gh pr merge 512"),
        outcome_of(&folder, "echo a#b; gh pr merge 512 # it's verified"),
    ];

    assert_eq!(outcomes, [(0, String::new()), (2, refused)]);
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_command_the_check_cannot_read_is_blocked_only_when_it_holds_merge() {
    let (folder, _) = unverified_pull_request("unreadable-command");

    let outcomes = [
        outcome_of(&folder, "cat <<EOF\nit's\nEOF"),
        outcome_of(&folder, "gh pr merge 512 'open"),
    ];

    assert_eq!(
        outcomes,
        [
            (0, String::new()),
            (
                2,
                "merge-needs-verified-head: cannot read the command (a single quote is not closed), so whether it \
                 merges is unknown\n"
                    .to_owned()
            )
        ]
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
