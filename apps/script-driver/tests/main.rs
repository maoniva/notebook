//! Tests of the driver, run as a process with no display, so each one ends before a window would open.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPTS_FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/notebook-test-support/scripts"
);

fn new_output_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from("/var/tmp/notebook-rust/tests/notebook-script-driver")
        .join(format!("{}-{name}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old output folder is removed");
    }
    folder
}

fn run_driver(arguments: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_notebook-script-driver"))
        .args(arguments)
        .env_clear()
        .output()
        .expect("the driver runs")
}

#[test]
fn a_script_for_another_host_is_not_run_and_says_so() {
    let output_folder = new_output_folder("another-host");
    let script = Path::new(SCRIPTS_FOLDER).join("scroll-small-library-on-ios.script");

    let output = run_driver(&[&script, &output_folder]);

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "{}: not run: the script runs under the host abilities of ios, which this host does not have\n",
            script.display()
        )
    );
    assert!(!output_folder.exists());
}

#[test]
fn the_driver_takes_one_script_and_an_output_folder() {
    let output = run_driver(&[Path::new("one.script")]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: usage: notebook-script-driver <script> <output-folder>\n"
    );
}

#[test]
fn a_script_that_cannot_be_read_fails_naming_it() {
    let output_folder = new_output_folder("missing-script");
    let script = Path::new(SCRIPTS_FOLDER).join("no-such-script.script");

    let output = run_driver(&[&script, &output_folder]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with(&format!(
            "{}:0: the script cannot be read: ",
            script.display()
        )),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}
