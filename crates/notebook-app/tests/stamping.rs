use std::path::{Path, PathBuf};
use std::process::Command;

use notebook_test_support::ScratchFolder;

const STAMPING: &str = include_str!("../src/interface_values.rs");

fn built_library(deps: &Path, crate_name: &str) -> PathBuf {
    let prefix = format!("lib{crate_name}-");
    std::fs::read_dir(deps)
        .expect("the test's build folder reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "rlib")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(&prefix))
        })
        .max_by_key(|path| {
            path.metadata()
                .and_then(|metadata| metadata.modified())
                .expect("a built library has a time it was written")
        })
        .unwrap_or_else(|| panic!("the test's build holds {crate_name}"))
}

struct Built {
    succeeded: bool,
    errors: String,
}

fn build_stamping(source: &str) -> Built {
    let test_program = std::env::current_exe().expect("the test knows its own program");
    let deps = test_program
        .parent()
        .expect("the test program lies in its build's folder");
    let folder =
        ScratchFolder::new("tests/notebook-app-stamping").expect("the scratch folder is made");
    let scratch = folder.path();
    let source_path = scratch.join("interface_values.rs");
    std::fs::write(&source_path, source).expect("the stamping is written to the scratch folder");
    let mut rustc = Command::new("rustc");
    rustc
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .args(["-D", "unused_variables"])
        .arg("--out-dir")
        .arg(scratch)
        .arg("-L")
        .arg(format!("dependency={}", deps.display()));
    for crate_name in [
        "notebook_editor",
        "notebook_model",
        "part_timing",
        "reactive_values",
    ] {
        rustc.arg("--extern").arg(format!(
            "{crate_name}={}",
            built_library(deps, crate_name).display()
        ));
    }
    let output = rustc.arg(&source_path).output().expect("rustc runs");
    Built {
        succeeded: output.status.success(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[test]
fn the_stamping_builds_on_its_own_with_every_field() {
    let built = build_stamping(STAMPING);

    assert!(built.succeeded, "{}", built.errors);
}

#[test]
fn a_field_left_out_of_the_stamping_fails_the_build() {
    let (making, stamping) = STAMPING
        .split_once("pub fn stamp_interface_values")
        .expect("the file holds the stamping");
    let line = "        search_text,\n";
    assert_eq!(stamping.matches(line).count(), 1);
    let left_out = format!(
        "{making}pub fn stamp_interface_values{}",
        stamping.replacen(line, "", 1)
    );

    let built = build_stamping(&left_out);

    assert!(!built.succeeded);
    assert!(built.errors.contains("`search_text`"), "{}", built.errors);
}

#[test]
fn a_field_read_but_not_stamped_fails_the_build() {
    let statement = "    values\n        .search_text\n        .set(time_part(SEARCH_TEXT, || search_text.clone()));\n";
    assert_eq!(STAMPING.matches(statement).count(), 1);

    let built = build_stamping(&STAMPING.replacen(statement, "", 1));

    assert!(!built.succeeded);
    assert!(built.errors.contains("`search_text`"), "{}", built.errors);
}
