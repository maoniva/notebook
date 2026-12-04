use std::path::Path;
use std::process::Command;

const SKIPPED_FOLDERS: &[&str] = &[".git", "target"];

/// One text file of the repository.
#[derive(Debug)]
pub struct TextFile {
    /// The path relative to the workspace root, with `/` between names.
    pub path: String,
    /// The file's text.
    pub text: String,
}

/// Reads every text file git tracks when the root is the top of a git repository, and otherwise every file under
/// the root outside `.git` and `target`, each path once though a merge that stopped lists it at three stages. A
/// file that holds a zero byte or is not UTF-8 is binary and left out, as is a tracked path that is not a readable
/// file.
pub fn read(root: &Path) -> Result<Vec<TextFile>, String> {
    let mut paths = if let Some(paths) = git_tracked_paths(root) {
        paths
    } else {
        let mut paths = Vec::new();
        collect_paths(root, "", &mut paths)?;
        paths
    };
    paths.sort();
    paths.dedup();
    Ok(paths
        .into_iter()
        .filter_map(|path| {
            let bytes = std::fs::read(root.join(&path)).ok()?;
            if bytes.contains(&0) {
                return None;
            }
            let text = String::from_utf8(bytes).ok()?;
            Some(TextFile { path, text })
        })
        .collect())
}

/// Whether the root is the top of a git repository.
pub fn is_repository_top(root: &Path) -> bool {
    let Some(top) = git_output(root, &["rev-parse", "--show-toplevel"]) else {
        return false;
    };
    let top = std::fs::canonicalize(top.trim_end_matches('\n')).ok();
    top.is_some() && top == std::fs::canonicalize(root).ok()
}

fn git_tracked_paths(root: &Path) -> Option<Vec<String>> {
    if !is_repository_top(root) {
        return None;
    }
    let listing = git_output(root, &["ls-files", "-z"])?;
    Some(
        listing
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// What a git command run in the root prints, or nothing when it cannot run or fails.
pub fn git_output(root: &Path, arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn collect_paths(root: &Path, folder: &str, paths: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(root.join(folder))
        .map_err(|error| format!("cannot read the folder {folder:?}: {error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read the folder {folder:?}: {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        if file_type.is_dir() {
            if !SKIPPED_FOLDERS.contains(&name.as_str()) {
                collect_paths(root, &path, paths)?;
            }
        } else if file_type.is_file() {
            paths.push(path);
        }
    }
    Ok(())
}
