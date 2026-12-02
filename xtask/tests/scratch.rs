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
