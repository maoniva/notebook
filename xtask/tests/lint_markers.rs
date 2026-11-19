use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: the lints tables of each Cargo.toml (docs/not-yet.md)\n";

#[test]
fn an_attribute_that_switches_a_lint_off_fails_naming_the_file_and_line() {
    let outcome = small_workspace("lint_marker_allow")
        .file(
            "crates/notebook-view/src/lib.rs",
            "#[derive(Debug)]\npub struct Height;\n\n#[allow(dead_code)]\nfn unused() {}\n",
        )
        .check(&["lint-markers"]);

    assert_eq!(
        outcome.output,
        "lint-markers | crates/notebook-view/src/lib.rs | rule 9: crates/notebook-view/src/lib.rs:4 \
         switches a check off; nothing is switched off at the spot in the code\n\
         lint-markers: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn expect_cfg_attr_and_rustfmt_skip_each_fail() {
    let outcome = small_workspace("lint_marker_forms")
        .file(
            "crates/notebook-app/src/lib.rs",
            "#![expect(clippy::pedantic)]\n\
             #[cfg_attr(test, allow(unused))]\n\
             #[rustfmt::skip]\n\
             #[deny(missing_docs)]\n\
             pub fn text() -> &'static str { \"#[allow(unused)]\" }\n",
        )
        .check(&["lint-markers"]);

    let places: Vec<&str> = outcome
        .output
        .lines()
        .filter_map(|line| line.strip_prefix("lint-markers | "))
        .filter_map(|line| line.split(" | ").nth(1))
        .map(|message| message.split(' ').nth(2).unwrap())
        .collect();
    assert_eq!(
        places,
        [
            "crates/notebook-app/src/lib.rs:1",
            "crates/notebook-app/src/lib.rs:2",
            "crates/notebook-app/src/lib.rs:3",
        ]
    );
    assert!(!outcome.succeeded);
}
