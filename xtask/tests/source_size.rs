use crate::fixture::{ALLOW_HINT, small_workspace};

fn lines(count: usize) -> String {
    "pub fn f() {}\n".repeat(count)
}

#[test]
fn files_at_their_limits_pass() {
    let outcome = small_workspace("size_at_limits")
        .file("crates/notebook-view/src/lib.rs", &lines(500))
        .file("crates/notebook-view/tests/main.rs", &lines(800))
        .check(&["source-size"]);

    assert_eq!(outcome.output, "source-size: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_source_file_and_a_test_file_over_their_limits_fail_naming_the_first_line_past_it() {
    let outcome = small_workspace("size_files_over")
        .file("crates/notebook-view/src/lib.rs", &lines(501))
        .file("crates/notebook-view/tests/main.rs", &lines(812))
        .check(&["source-size"]);

    assert_eq!(
        outcome.output,
        "source-size | crates/notebook-view/src/lib.rs | rule 8: crates/notebook-view/src/lib.rs:501 \
         is past the limit; a source file stays within 500 lines, and this one has 501\n\
         source-size | crates/notebook-view/tests/main.rs | rule 8: \
         crates/notebook-view/tests/main.rs:801 is past the limit; a test file stays within 800 lines, \
         and this one has 812\n\
         source-size: 2 failures\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_over_its_limit_fails() {
    let mut fixture =
        small_workspace("size_crate_over").file("crates/notebook-view/src/lib.rs", "");
    for index in 0..41 {
        fixture = fixture.file(
            &format!("crates/notebook-view/src/part_{index}.rs"),
            &lines(500),
        );
    }
    let outcome = fixture.check(&["source-size"]);

    assert_eq!(
        outcome.output,
        "source-size | crates/notebook-view | rule 8: crates/notebook-view holds 20500 lines of Rust; \
         a crate stays within 20000 lines, and one that passes it is split along a concept\n\
         source-size: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
}
