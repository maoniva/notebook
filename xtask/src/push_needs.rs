use std::path::Path;
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask push-needs <remote-commit> <local-commit>";
const ZERO_COMMIT: &str = "0000000000000000000000000000000000000000";

enum PushNeeds {
    Docs,
    Verify,
}

/// Prints what a push from the remote commit to the local commit must pass before it leaves: `docs` when every
/// file it changes is Markdown, so only the checks that read docs can fail, and `verify` otherwise, including when
/// there is no remote commit to compare with.
pub fn run(root: &Path, commits: &[String]) -> ExitCode {
    let [remote_commit, local_commit] = commits else {
        println!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let needs = push_needs(root, remote_commit, local_commit);
    println!(
        "{}",
        match needs {
            PushNeeds::Docs => "docs",
            PushNeeds::Verify => "verify",
        }
    );
    ExitCode::SUCCESS
}

fn push_needs(root: &Path, remote_commit: &str, local_commit: &str) -> PushNeeds {
    if remote_commit == ZERO_COMMIT {
        return PushNeeds::Verify;
    }
    let Some(changed_paths) = changed_paths(root, remote_commit, local_commit) else {
        return PushNeeds::Verify;
    };
    if changed_paths.iter().all(|path| {
        Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "md")
    }) {
        PushNeeds::Docs
    } else {
        PushNeeds::Verify
    }
}

fn changed_paths(root: &Path, remote_commit: &str, local_commit: &str) -> Option<Vec<String>> {
    let output = Command::new("git")
        .args(["diff", "--no-renames", "--name-only", "-z"])
        .arg(format!("{remote_commit}..{local_commit}"))
        .arg("--")
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let names = String::from_utf8(output.stdout).ok()?;
    Some(
        names
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}
