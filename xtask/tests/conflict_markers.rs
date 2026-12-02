use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: a line of seven equals signs in a Markdown file right under a line of \
                           text, where it underlines a heading, and in a git repository the files git does not \
                           track\n";

fn marker(sign: char) -> String {
    sign.to_string().repeat(7)
}

fn conflict(ours: &str, theirs: &str) -> String {
    format!(
        "{} HEAD\n{ours}\n{}\n{theirs}\n{} phase-2-sidebars\n",
        marker('<'),
        marker('='),
        marker('>')
    )
}

#[test]
fn a_conflict_left_in_a_markdown_file_fails_at_each_marker_line() {
    let text = format!(
        "# Not yet\n\n| What | Why |\n|---|---|\n{}",
        conflict("| Search | later |", "| Sync | later |")
    );
    let outcome = small_workspace("conflict_markdown")
        .file("docs/not-yet.md", &text)
        .check(&["conflict-markers"]);

    assert_eq!(
        outcome.output,
        "conflict-markers | docs/not-yet.md | rule 14: docs/not-yet.md:5 holds a conflict marker; \
         resolve the conflict\n\
         conflict-markers | docs/not-yet.md | rule 14: docs/not-yet.md:9 holds a conflict marker; \
         resolve the conflict\n\
         conflict-markers: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn every_kind_of_text_file_is_read_and_a_lone_divider_fails_outside_markdown() {
    let diff3 = format!(
        "[package]\n{} HEAD\nname = \"a\"\n{} base\nname = \"b\"\n{}\nname = \"c\"\n{} other\n",
        marker('<'),
        marker('|'),
        marker('='),
        marker('>')
    );
    let outcome = small_workspace("conflict_kinds")
        .file("crates/notebook-app/Cargo.toml.orig", &diff3)
        .file(
            ".githooks/pre-push",
            &format!("#!/bin/sh\n{}\n", marker('=')),
        )
        .file("services/sync/src/index.ts", &conflict("a();", "b();"))
        .file("docs/notes.md", &format!("Text\n\n{}\n", marker('=')))
        .check(&["conflict-markers"]);

    let places: Vec<&str> = outcome
        .output
        .lines()
        .filter_map(|line| line.strip_prefix("conflict-markers | "))
        .filter_map(|line| line.split(" | ").nth(1))
        .map(|message| message.split(' ').nth(2).unwrap())
        .collect();
    assert_eq!(
        places,
        [
            ".githooks/pre-push:2",
            "crates/notebook-app/Cargo.toml.orig:2",
            "crates/notebook-app/Cargo.toml.orig:4",
            "crates/notebook-app/Cargo.toml.orig:6",
            "crates/notebook-app/Cargo.toml.orig:8",
            "docs/notes.md:3",
            "services/sync/src/index.ts:1",
            "services/sync/src/index.ts:3",
            "services/sync/src/index.ts:5",
        ]
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_heading_underline_longer_markers_and_binary_files_pass() {
    let outcome = small_workspace("conflict_lookalikes")
        .file(
            "README.md",
            &format!("Notebook\n{}\n\nText.\n", marker('=')),
        )
        .file(
            "docs/drawing.md",
            &format!("{}<\n{}=\n", marker('<'), marker('=')),
        )
        .file("assets/frame.png", &format!("\u{0}\n{}\n", marker('<')))
        .file("crates/notebook-app/src/lib.rs", "")
        .check(&["conflict-markers"]);

    assert_eq!(
        outcome.output,
        "conflict-markers: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn in_a_git_repository_only_tracked_files_are_read() {
    let outcome = small_workspace("conflict_git")
        .file("docs/tracked.md", &conflict("a", "b"))
        .file("docs/untracked.md", &conflict("a", "b"))
        .tracked_by_git(&["docs/tracked.md"])
        .check(&["conflict-markers"]);

    let places: Vec<&str> = outcome
        .output
        .lines()
        .filter_map(|line| line.strip_prefix("conflict-markers | "))
        .filter_map(|line| line.split(" | ").next())
        .collect();
    assert_eq!(places, ["docs/tracked.md", "docs/tracked.md"]);
    assert!(!outcome.succeeded);
}

#[test]
fn a_path_left_unmerged_in_git_is_read_once() {
    let outcome = small_workspace("conflict_unmerged")
        .file("notes.txt", &conflict("ours", "theirs"))
        .tracked_by_git(&["notes.txt"])
        .unmerged_in_git("notes.txt")
        .check(&["conflict-markers"]);

    assert_eq!(
        outcome.output,
        "conflict-markers | notes.txt | rule 14: notes.txt:1 holds a conflict marker; resolve the conflict\n\
         conflict-markers | notes.txt | rule 14: notes.txt:3 holds a conflict marker; resolve the conflict\n\
         conflict-markers | notes.txt | rule 14: notes.txt:5 holds a conflict marker; resolve the conflict\n\
         conflict-markers: 3 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
