use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const WORKTREE_FOLDERS: &str = "/var/tmp/notebook-rust/worktrees";
const RUNS_KEPT: usize = 10;

/// Makes a folder for one run of `task` in the worktree at `root`, `<worktree scratch folder>/<task>/<time>-<process>`,
/// first removing the oldest of the task's run folders beyond the nine latest, so that ten are kept with it.
pub fn new_run_folder(root: &Path, task: &str) -> Result<PathBuf, String> {
    let worktree = root.file_name().unwrap_or(root.as_os_str());
    let runs = Path::new(WORKTREE_FOLDERS).join(worktree).join(task);
    fs::create_dir_all(&runs)
        .map_err(|error| format!("cannot make {}: {error}", runs.display()))?;
    let mut earlier = earlier_runs(&runs)?;
    earlier.sort();
    let removed = earlier.len().saturating_sub(RUNS_KEPT - 1);
    for run in &earlier[..removed] {
        remove_folder(run)?;
    }
    let run = runs.join(format!("{}-{}", now()?, std::process::id()));
    fs::create_dir(&run).map_err(|error| format!("cannot make {}: {error}", run.display()))?;
    Ok(run)
}

/// Removes what a measurement worked on and its report does not read, the copies of the library with their journal
/// files and the folders of its session and caches, and leaves its logs.
pub fn keep_only_the_logs(folder: &Path) -> Result<(), String> {
    for path in entries(folder)? {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() && ["session", "program-cache"].contains(&name.as_ref()) {
            remove_folder(&path)?;
        } else if path.is_file() && name.contains(".sqlite") {
            fs::remove_file(&path)
                .map_err(|error| format!("cannot remove {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

fn earlier_runs(runs: &Path) -> Result<Vec<PathBuf>, String> {
    let mut earlier = entries(runs)?;
    earlier.retain(|path| path.is_dir() && is_a_run(path));
    Ok(earlier)
}

fn is_a_run(folder: &Path) -> bool {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let parts: Vec<&str> = name.split('-').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(|error| format!("cannot read {}: {error}", folder.display()))
}

fn remove_folder(folder: &Path) -> Result<(), String> {
    fs::remove_dir_all(folder)
        .map_err(|error| format!("cannot remove {}: {error}", folder.display()))
}

fn now() -> Result<String, String> {
    let output = Command::new("date")
        .arg("+%Y%m%d-%H%M%S")
        .output()
        .map_err(|error| format!("cannot run date: {error}"))?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}
