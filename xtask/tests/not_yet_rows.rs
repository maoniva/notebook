use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const NOT_CHECKED: &str = "  not checked: a reason that puts something off in words other than until, for now, later, \
                           yet, waits on and put off (docs/not-yet.md)\n";

const NOT_YET: &str = "# Not built yet

## Checks

| Missing | Where it plugs in |
|---|---|
| The 56 functions that took a tuple before the tuple check. Each takes a struct when its file is next changed. | the functions `exceptions.txt` names |
| `notebook-store-sqlite` in the platforms check for macOS and iOS. | a way to compile C for Apple on Linux |
";

fn workspace_with_rows(name: &str, exceptions: &str) -> Fixture {
    small_workspace(name)
        .file("docs/not-yet.md", NOT_YET)
        .exceptions(exceptions)
}

#[test]
fn a_reason_that_puts_something_off_and_names_its_row_passes() {
    let outcome = workspace_with_rows(
        "not_yet_rows_named",
        "# check | place | reason\n\
         tuple-parameters | crates/notebook-view/src/lib.rs draw | predates the check; it waits on its row \
         (docs/not-yet.md, \"the 56 functions that took a tuple\")\n\
         platforms | notebook-store-sqlite for aarch64-apple-ios | rusqlite's bundled SQLite compiles C, which cc-rs \
         cannot do for Apple on Linux\n",
    )
    .check(&["not-yet-rows"]);

    assert_eq!(
        outcome.output,
        "not-yet-rows: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_reason_that_puts_something_off_with_no_row_or_a_row_not_there_fails() {
    let outcome = workspace_with_rows(
        "not_yet_rows_missing",
        "# check | place | reason\n\
         tuple-parameters | crates/notebook-view/src/lib.rs draw | kept until the view is split\n\
         tuple-parameters | crates/notebook-view/src/lib.rs scroll | a struct for now\n\
         platforms | notebook-sync-net for aarch64-apple-ios | ring compiles C (docs/not-yet.md, \"ring for Apple\")\n\
         platforms | notebook-store-sqlite for aarch64-apple-ios | not compiled for Apple yet (docs/not-yet.md, \
         \"`notebook-store-sqlite` in the platforms check\")\n",
    )
    .check(&["not-yet-rows"]);

    assert_eq!(
        outcome.output,
        "not-yet-rows | tuple-parameters crates/notebook-view/src/lib.rs draw | rule 26: exceptions.txt:2 the reason \
         puts something off (\"until\") and names no row of docs/not-yet.md; add the row and name it as \
         (docs/not-yet.md, \"words of the row\")\n\
         not-yet-rows | tuple-parameters crates/notebook-view/src/lib.rs scroll | rule 26: exceptions.txt:3 the \
         reason puts something off (\"for now\") and names no row of docs/not-yet.md; add the row and name it as \
         (docs/not-yet.md, \"words of the row\")\n\
         not-yet-rows | platforms notebook-sync-net for aarch64-apple-ios | rule 26: exceptions.txt:4 the reason \
         names (docs/not-yet.md, \"ring for Apple\"), words no row of docs/not-yet.md holds\n\
         not-yet-rows: 3 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_row_named_by_too_few_words_or_across_two_cells_fails() {
    let outcome = workspace_with_rows(
        "not_yet_rows_loose",
        "# check | place | reason\n\
         tuple-parameters | crates/notebook-view/src/lib.rs draw | waits on its row (docs/not-yet.md, \"tuple check\")\n\
         tuple-parameters | crates/notebook-view/src/lib.rs scroll | waits on its row (docs/not-yet.md, \"is next \
         changed. | the functions\")\n",
    )
    .check(&["not-yet-rows"]);

    assert_eq!(
        outcome.output,
        "not-yet-rows | tuple-parameters crates/notebook-view/src/lib.rs draw | rule 26: exceptions.txt:2 the reason \
         names (docs/not-yet.md, \"tuple check\"), fewer than 3 words, which may not pick out one row; quote more of \
         it\n\
         not-yet-rows | tuple-parameters crates/notebook-view/src/lib.rs scroll | rule 26: exceptions.txt:3 the \
         reason names (docs/not-yet.md, \"is next changed. | the functions\"), words no row of docs/not-yet.md \
         holds\n\
         not-yet-rows: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
