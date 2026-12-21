use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder for one test of `area`, made afresh under `/var/tmp` for this run of the tests.
pub fn empty_folder(area: &str, test: &str) -> PathBuf {
    let folder = Path::new("/var/tmp/notebook-rust")
        .join(format!("host-linux-{area}"))
        .join(format!("{test}-{}", std::process::id()));
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}
