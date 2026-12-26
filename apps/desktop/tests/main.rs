//! Tests of the program, run as a process with a home folder of its own, each stopping before it opens a window.

use std::path::Path;
use std::process::{Command, Output};

use notebook_test_support::ScratchFolder;

fn new_home_folder() -> ScratchFolder {
    ScratchFolder::new("tests/notebook-desktop").expect("the home folder is made")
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
        let home_folder = new_home_folder();
        let home = home_folder.path();
        let share = home.join(".local/share");
        let named = share.join(old_folder).join("library.sqlite");

        let output = run_program(home, &[&named]);

        assert!(!output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "notebook-desktop: {} is inside another app's data folder, which com.maoniva.notebook never \
                 opens\n",
                named.display()
            )
        );
        assert!(!share.exists());
    }
}

#[test]
fn the_program_takes_at_most_one_library() {
    let home_folder = new_home_folder();
    let home = home_folder.path();

    let output = run_program(home, &[Path::new("one.sqlite"), Path::new("two.sqlite")]);

    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-desktop: usage: notebook-desktop [library-file]\n"
    );
    assert!(!home.join(".local").exists());
}

#[test]
fn the_program_refuses_an_unknown_option_and_makes_nothing() {
    let home_folder = new_home_folder();
    let home = home_folder.path();

    let output = run_program(home, &[Path::new("--help")]);

    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-desktop: unknown option --help; usage: notebook-desktop [library-file]\n"
    );
    assert!(!home.join(".local").exists());
}

#[cfg(not(feature = "layer-switches"))]
#[test]
fn the_program_people_run_has_no_switch_of_frame_layers() {
    for switch in [
        "--layers-off",
        "--layers-on",
        "--straight-through",
        "--band-length",
    ] {
        let home_folder = new_home_folder();
        let home = home_folder.path();

        let output = run_program(home, &[Path::new(switch)]);

        assert!(!output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "notebook-desktop: unknown option {switch}; usage: notebook-desktop [library-file]\n"
            )
        );
    }
}

#[cfg(feature = "layer-switches")]
#[test]
fn the_program_built_with_the_switches_of_frame_layers_reads_them() {
    let home_folder = new_home_folder();
    let home = home_folder.path();

    let output = run_program(home, &["--layers-off", "sidebar"].map(Path::new));

    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-desktop: there is no kind of layer named sidebar; the kinds are root, scrolled-content, \
         notebook-view, panes, animations, overlays; its switches are [--layers-off <kind>[,<kind>...]] \
         [--layers-on <kind>[,<kind>...]] [--straight-through] [--band-length <points>]\n"
    );
    assert!(!home.join(".local").exists());
}

#[test]
fn skia_s_licence_notice_lies_beside_the_program() {
    let program = Path::new(env!("CARGO_BIN_EXE_notebook-desktop"));
    let licences = std::fs::read_to_string(program.with_file_name("LICENSES.txt"))
        .expect("a licences file lies beside the program");

    assert!(licences.starts_with(
        "Notebook draws with Skia, under this licence:\n\nCopyright (c) 2011 Google Inc."
    ));
    assert!(licences.contains("Neither the name of the copyright holder nor the names of its"));
}
