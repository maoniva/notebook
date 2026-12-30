use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The path of a folder for one test's files, `<worktree scratch folder>/tests/xtask/<name>-<process>`. The
/// worktree's folder is `/var/tmp/notebook-rust/worktrees/<name of the checkout's folder>`, as
/// `notebook-test-support`'s `worktree_scratch_folder` and `tools/worktree-scratch-folder.sh` name it.
pub fn test_folder(name: &str) -> PathBuf {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::file_name)
        .expect("the checkout's folder has a name");
    Path::new("/var/tmp/notebook-rust/worktrees")
        .join(checkout)
        .join("tests/xtask")
        .join(format!("{name}-{}", std::process::id()))
}

/// Writes a shell program that stands in for a real one at `path`, and makes its folder.
pub fn write_program(path: &Path, script: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    fs::write(path, format!("#!/bin/sh\n{script}")).expect("a program");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("a program that runs");
}

/// The value of `PATH` that finds the programs in `folder` before any other.
pub fn path_with_programs_first(folder: &Path) -> String {
    format!(
        "{}:{}",
        folder.display(),
        std::env::var("PATH").expect("a PATH")
    )
}
