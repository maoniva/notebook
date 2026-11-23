use std::fs;
use std::path::Path;

use crate::fixture::{SMALL_PICTURE, small_workspace};

#[test]
fn check_with_no_names_runs_every_check_in_order() {
    let outcome = small_workspace("every_check")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&[]);

    assert_eq!(
        outcome.output,
        "layers-file: ok\nlayer-order: ok\nkit-crates: ok\nheavy-libraries: ok\nlayer-picture: ok\n\
         database-queries: ok\n  not checked: queries built from pieces at run time or written in a macro \
         (docs/not-yet.md)\nplatform-checks: ok\n  not checked: platform checks made at run time other than \
         std::env::consts (docs/not-yet.md)\nunsafe: ok\nplatforms: ok\n  \
         not checked: linking a program, the targets x86_64-apple-darwin and aarch64-apple-ios-sim, the \
         programs, the tools and the test-only crates but the platform crates, Objective-C method names in \
         defined classes, which system versions have an API, and running (docs/research/apple-check-from-linux.md)\n\
         source-size: ok\nlint-markers: ok\n  not checked: the lints tables of each Cargo.toml \
         (docs/not-yet.md)\ncomments: ok\nscroller-requests: ok\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_check_name_that_does_not_exist_fails_listing_the_checks() {
    let outcome = small_workspace("unknown_check").check(&["layering"]);

    assert_eq!(
        outcome.output,
        "there is no check named layering; the checks are layers-file, layer-order, kit-crates, \
         heavy-libraries, layer-picture, database-queries, platform-checks, unsafe, platforms, \
         source-size, lint-markers, comments, scroller-requests\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn check_docs_runs_only_the_checks_that_read_docs() {
    let outcome = small_workspace("docs_checks")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&["--docs"]);

    assert_eq!(outcome.output, "layer-picture: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn check_docs_runs_every_check_whose_source_names_a_markdown_file() {
    let checks_folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/checks");
    let mut expected: Vec<String> = fs::read_dir(checks_folder)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .filter(|source| names_markdown_file(source))
        .map(|source| check_name(&source).to_owned())
        .collect();
    expected.sort();

    let outcome = small_workspace("docs_checks_found")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&["--docs"]);

    let mut checks_run: Vec<String> = outcome
        .output
        .lines()
        .filter_map(|line| line.strip_suffix(": ok"))
        .map(str::to_owned)
        .collect();
    checks_run.sort();
    assert_eq!(checks_run, expected);
}

#[test]
fn check_docs_with_check_names_fails() {
    let outcome = small_workspace("docs_and_names").check(&["--docs", "layer-order"]);

    assert_eq!(
        outcome.output,
        "cargo xtask check takes either --docs or the names of checks, not both\n"
    );
    assert!(!outcome.succeeded);
}

fn check_name(source: &str) -> &str {
    let after_name = source.split_once("name: \"").unwrap().1;
    after_name.split_once('"').unwrap().0
}

fn names_markdown_file(source: &str) -> bool {
    source.lines().any(|line| {
        let line = line.trim();
        line.starts_with("const ") && line.ends_with(".md\";")
    })
}
