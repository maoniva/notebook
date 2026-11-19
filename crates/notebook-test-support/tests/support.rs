use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

/// A new, empty folder under `/var/tmp/notebook-rust/` for one test's files.
pub fn new_test_folder() -> PathBuf {
    let folder = PathBuf::from("/var/tmp/notebook-rust/tests/notebook-test-support").join(format!(
        "{}-{}",
        std::process::id(),
        NEXT_FOLDER.fetch_add(1, Ordering::Relaxed)
    ));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old test folder is removed");
    }
    std::fs::create_dir_all(&folder).expect("the test folder is made");
    folder
}
