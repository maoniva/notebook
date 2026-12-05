use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fixture::small_workspace;

const REPOSITORY_ENVIRONMENT: [&str; 17] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_INTERNAL_SUPER_PREFIX",
    "GIT_NAMESPACE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Clears the variables that point git at one repository whatever folder it runs in, those of `git rev-parse
/// --local-env-vars` with `GIT_NAMESPACE` and `GIT_INTERNAL_SUPER_PREFIX`, so that git, and a script that runs git,
/// finds the repository of the folder the command runs in. Git hands them to a hook, so a test run from a hook would
/// otherwise act on the repository being pushed.
pub fn in_folder_repository(command: &mut Command) -> &mut Command {
    for name in REPOSITORY_ENVIRONMENT {
        command.env_remove(name);
    }
    command
}

const DECOY_CONFIG: &str = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n";

const FIXTURE_NAME: &str = "git_environment_decoy";

fn decoy_repository() -> PathBuf {
    let folder = crate::scratch::test_folder("git-environment-decoy");
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a scratch folder");
    let initialised = in_folder_repository(Command::new("git").args(["init", "--quiet"]))
        .current_dir(&folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .expect("git runs");
    assert!(initialised.success());
    let git_folder = folder.join(".git");
    fs::write(git_folder.join("config"), DECOY_CONFIG).expect("the decoy's config");
    git_folder
}

fn files_under(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(&next).expect("a readable folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(
                    path.strip_prefix(folder)
                        .expect("under the folder")
                        .display()
                        .to_string(),
                );
            }
        }
    }
    found.sort();
    found
}

#[test]
#[ignore = "run by a_fixture_repository_is_made_in_its_folder_under_a_hook_s_git_dir, with GIT_DIR set"]
fn fixture_repository_and_check_under_a_hook_s_git_dir() {
    let divider = "=".repeat(7);
    let outcome = small_workspace(FIXTURE_NAME)
        .file("tracked.txt", &format!("ours\n{divider}\ntheirs\n"))
        .file("untracked.txt", &format!("ours\n{divider}\ntheirs\n"))
        .tracked_by_git(&["tracked.txt"])
        .remote_branch("origin/main", &[("tracked.txt", "on main\n")])
        .check(&["conflict-markers"]);

    assert_eq!(
        outcome.output.lines().next(),
        Some(
            "conflict-markers | tracked.txt | rule 14: tracked.txt:2 holds a conflict marker; resolve the conflict"
        )
    );
}

#[test]
fn a_fixture_repository_is_made_in_its_folder_under_a_hook_s_git_dir() {
    let decoy = decoy_repository();

    let run = Command::new(std::env::current_exe().expect("the test program"))
        .args([
            "--exact",
            "git_environment::fixture_repository_and_check_under_a_hook_s_git_dir",
            "--ignored",
        ])
        .env("GIT_DIR", &decoy)
        .output()
        .expect("the test program runs");

    let printed = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success() && printed.contains("1 passed"),
        "{printed}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        fs::read_to_string(decoy.join("config")).expect("the decoy's config"),
        DECOY_CONFIG
    );
    assert_eq!(files_under(&decoy.join("refs")), Vec::<String>::new());
    assert_eq!(
        files_under(&decoy.join("objects"))
            .into_iter()
            .filter(|path| !path.starts_with("info") && !path.starts_with("pack"))
            .count(),
        0
    );
    assert!(!decoy.join("index").exists());
    let fixture_git_folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fixtures")
        .join(FIXTURE_NAME)
        .join(".git");
    assert_eq!(
        files_under(&fixture_git_folder.join("refs/remotes")),
        ["origin/main"]
    );
}
