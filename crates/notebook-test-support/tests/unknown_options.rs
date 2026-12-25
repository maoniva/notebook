use std::process::Command;

use crate::support::new_test_folder;

const PROGRAMS_AND_USAGES: [(&str, &str); 14] = [
    (
        env!("CARGO_BIN_EXE_run-generated-runs"),
        "usage: run-generated-runs [<first-seed> <seeds> <length>] | --once <seed> <length> | --shrunk <seed> \
         <length>",
    ),
    (
        env!("CARGO_BIN_EXE_generate-library"),
        "usage: generate-library <small|large|notebooks> [--path <file> | --if-missing] | --text <text-file>... \
         --path <file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-reading"),
        "usage: measure-reading <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_save-viewport-anchor"),
        "usage: save-viewport-anchor <recipe> <library-file> <note> <block>",
    ),
    (
        env!("CARGO_BIN_EXE_save-note-order"),
        "usage: save-note-order <library-file> <written|created|edited>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-note-list"),
        "usage: measure-note-list <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-layout-settings"),
        "usage: measure-layout-settings <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-notebook-switching"),
        "usage: measure-notebook-switching <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-saving-while-pulling"),
        "usage: measure-saving-while-pulling <library-file> <other-device's-library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-sidebars"),
        "usage: measure-sidebars <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-unchanged-frames"),
        "usage: measure-unchanged-frames <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-search"),
        "usage: measure-search <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-saving"),
        "usage: measure-saving <library-file>",
    ),
    (
        env!("CARGO_BIN_EXE_measure-slice-writing"),
        "usage: measure-slice-writing <library-file>",
    ),
];

#[test]
fn every_program_refuses_an_unknown_option_with_its_usage_and_makes_nothing() {
    for (program, usage) in PROGRAMS_AND_USAGES {
        let folder = new_test_folder();

        let output = Command::new(program)
            .arg("--help")
            .current_dir(folder.path())
            .output()
            .expect("the program runs");

        assert_eq!(output.status.code(), Some(2), "{program}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!("unknown option --help; {usage}\n")
        );
        let made = std::fs::read_dir(folder.path())
            .expect("the folder is read")
            .count();
        assert_eq!(made, 0, "{program} made a file");
    }
}

#[test]
fn an_unknown_option_after_a_library_file_is_refused_too() {
    let folder = new_test_folder();

    let output = Command::new(env!("CARGO_BIN_EXE_measure-saving-while-pulling"))
        .args(["one.sqlite", "--verbose"])
        .current_dir(folder.path())
        .output()
        .expect("the program runs");

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "unknown option --verbose; usage: measure-saving-while-pulling <library-file> \
         <other-device's-library-file>\n"
    );
}
