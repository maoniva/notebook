//! Writes one test for each script in `scripts/`, so the test program runs every script and a new script needs no
//! Rust of its own.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let scripts_folder = Path::new("scripts");
    println!("cargo::rerun-if-changed=scripts");
    let mut names: Vec<String> = std::fs::read_dir(scripts_folder)
        .expect("the scripts folder is read")
        .map(|entry| entry.expect("a script's entry is read").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "script")
        })
        .map(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a script's name is text")
                .to_owned()
        })
        .collect();
    names.sort();
    let mut tests = String::new();
    for name in &names {
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
            "the script name {name:?} holds more than small letters, digits and hyphens"
        );
        let test_name = name.replace('-', "_");
        writeln!(
            tests,
            "#[test]\nfn {test_name}() {{\n    notebook_test_support::assert_script_file_passes(std::path::Path::new(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/scripts/{name}.script\")));\n}}"
        )
        .expect("writing to a string never fails");
    }
    let out_folder = std::env::var_os("OUT_DIR").expect("cargo names the output folder");
    std::fs::write(Path::new(&out_folder).join("scripts.rs"), tests)
        .expect("the tests of the scripts are written");
}
