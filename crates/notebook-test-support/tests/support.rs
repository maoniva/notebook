use notebook_test_support::{ScratchFolder, ScriptFailure};

/// A new, empty folder under the worktree's scratch folder for one test's files, removed when the test passes.
pub fn new_test_folder() -> ScratchFolder {
    ScratchFolder::new("tests/notebook-test-support").expect("the test folder is made")
}

/// Removes the library a script that failed on purpose kept on disk.
pub fn remove_kept_library(failure: &ScriptFailure) {
    if let Some(folder) = failure
        .kept_library
        .as_ref()
        .and_then(|library| library.parent())
    {
        std::fs::remove_dir_all(folder).expect("the kept library is removed");
    }
}
