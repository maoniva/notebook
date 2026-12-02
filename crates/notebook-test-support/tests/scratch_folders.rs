use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use notebook_test_support::ScratchFolder;

const SWEPT_AREA: &str = "/var/tmp/notebook-rust/tests/notebook-test-support-sweeping";

fn folder_aged(path: &Path, age: Duration) {
    std::fs::create_dir_all(path).expect("the folder is made");
    std::fs::File::open(path)
        .and_then(|folder| folder.set_modified(SystemTime::now() - age))
        .expect("the folder's time is set");
}

#[test]
fn a_scratch_folder_is_made_under_its_area_and_removed_when_the_test_passes() {
    let folder = ScratchFolder::new("tests/notebook-test-support").expect("the folder is made");
    let path = folder.path().to_path_buf();
    std::fs::write(path.join("library.sqlite"), "written").expect("a file is written");
    assert!(path.starts_with("/var/tmp/notebook-rust/tests/notebook-test-support"));
    assert!(path.is_dir());

    drop(folder);

    assert!(!path.exists());
}

#[test]
fn a_scratch_folder_of_a_test_that_panics_is_kept() {
    let mut path = PathBuf::new();

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        let folder = ScratchFolder::new("tests/notebook-test-support").expect("the folder is made");
        path = folder.path().to_path_buf();
        panic!("the test fails");
    }));

    assert!(panicked.is_err());
    assert!(path.is_dir());
    std::fs::remove_dir_all(&path).expect("the kept folder is removed");
}

#[test]
fn a_kept_scratch_folder_stays_on_disk() {
    let folder = ScratchFolder::new("tests/notebook-test-support").expect("the folder is made");

    let path = folder.keep();

    assert!(path.is_dir());
    std::fs::remove_dir_all(&path).expect("the kept folder is removed");
}

#[test]
fn making_a_scratch_folder_sweeps_its_area_of_folders_more_than_a_day_old() {
    let area = Path::new(SWEPT_AREA);
    let two_days_old = area.join("1-0");
    let an_hour_old = area.join("2-0");
    folder_aged(&two_days_old, Duration::from_hours(48));
    folder_aged(&an_hour_old, Duration::from_hours(1));

    let folder =
        ScratchFolder::new("tests/notebook-test-support-sweeping").expect("the folder is made");

    assert!(!two_days_old.exists());
    assert!(an_hour_old.is_dir());
    assert!(folder.path().is_dir());
    std::fs::remove_dir_all(&an_hour_old).expect("the recent folder is removed");
}

#[test]
fn a_scratch_folder_leaves_a_folder_of_the_same_name_from_an_earlier_process() {
    let area = Path::new("/var/tmp/notebook-rust/tests/notebook-test-support-reused-process-ids");
    let earlier_process_folders: Vec<PathBuf> = (0..100)
        .map(|n| area.join(format!("{}-{n}", std::process::id())))
        .collect();
    for folder in &earlier_process_folders {
        std::fs::create_dir_all(folder).expect("the earlier process's folder is made");
        std::fs::write(folder.join("library.sqlite"), "kept").expect("its library is written");
    }

    let folder = ScratchFolder::new("tests/notebook-test-support-reused-process-ids")
        .expect("the folder is made");

    for earlier in &earlier_process_folders {
        assert!(
            earlier.join("library.sqlite").is_file(),
            "{} was removed",
            earlier.display()
        );
    }
    assert!(!earlier_process_folders.contains(&folder.path().to_path_buf()));
    assert!(
        folder
            .path()
            .read_dir()
            .expect("the folder is read")
            .next()
            .is_none()
    );
    for earlier in &earlier_process_folders {
        std::fs::remove_dir_all(earlier).expect("the earlier folder is removed");
    }
}
