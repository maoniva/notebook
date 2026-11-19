//! Tests of the program, run as a process with a home folder of its own and no window system.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn new_home_folder(name: &str) -> PathBuf {
    let home = PathBuf::from("/var/tmp/notebook-rust/tests/notebook-desktop")
        .join(format!("{}-{name}", std::process::id()));
    if home.exists() {
        std::fs::remove_dir_all(&home).expect("the old home folder is removed");
    }
    std::fs::create_dir_all(&home).expect("the home folder is made");
    home
}

fn run_program(home: &Path, arguments: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_notebook-desktop"))
        .args(arguments)
        .env_clear()
        .env("HOME", home)
        .output()
        .expect("the program runs")
}

#[test]
fn the_program_refuses_a_library_in_either_old_app_s_data_folder_and_makes_nothing() {
    for old_folder in ["com.avinoam.notebook", "com.avinoam.notebook2"] {
        let home = new_home_folder(old_folder);
        let share = home.join(".local/share");
        let named = share.join(old_folder).join("library.sqlite");

        let output = run_program(&home, &[&named]);

        assert!(!output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "notebook-desktop: {} is inside another app's data folder, which com.avinoam.notebook-rust never \
                 opens\n",
                named.display()
            )
        );
        assert!(!share.exists());
    }
}

#[test]
fn with_no_library_named_the_program_uses_its_own_data_folder() {
    let home = new_home_folder("own-data-folder");

    let output = run_program(&home, &[]);

    assert!(!output.status.success());
    assert!(home.join(".local/share/com.avinoam.notebook-rust").is_dir());
    assert_eq!(
        std::fs::read_dir(home.join(".local/share"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>(),
        ["com.avinoam.notebook-rust"]
    );
}

#[test]
fn the_program_takes_at_most_one_library() {
    let home = new_home_folder("two-libraries");

    let output = run_program(&home, &[Path::new("one.sqlite"), Path::new("two.sqlite")]);

    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-desktop: usage: notebook-desktop [library-file]\n"
    );
    assert!(!home.join(".local").exists());
}
