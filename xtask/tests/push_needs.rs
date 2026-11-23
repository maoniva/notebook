use crate::fixture::Fixture;

const ZERO_COMMIT: &str = "0000000000000000000000000000000000000000";

fn library_history(name: &str) -> (Fixture, String) {
    let mut fixture = Fixture::new(name)
        .file("README.md", "# Notebook\n")
        .file("docs/architecture.md", "# Architecture\n")
        .file("crates/notebook-model/src/lib.rs", "pub struct Note;\n");
    let first_commit = fixture.commit();
    (fixture, first_commit)
}

#[test]
fn a_push_that_changes_only_markdown_files_needs_the_docs_checks() {
    let (fixture, first_commit) = library_history("push_markdown");
    let mut fixture = fixture
        .file("docs/architecture.md", "# Architecture\n\nMore.\n")
        .file("docs/open-questions/new.md", "# A question\n");
    let second_commit = fixture.commit();

    let outcome = fixture.push_needs(&[&first_commit, &second_commit]);

    assert_eq!(outcome.output, "docs\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_push_that_changes_a_source_file_needs_verify() {
    let (fixture, first_commit) = library_history("push_source");
    let mut fixture = fixture
        .file("docs/architecture.md", "# Architecture\n\nMore.\n")
        .file("crates/notebook-model/src/lib.rs", "pub struct Note(u8);\n");
    let second_commit = fixture.commit();

    let outcome = fixture.push_needs(&[&first_commit, &second_commit]);

    assert_eq!(outcome.output, "verify\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_push_that_removes_a_source_file_needs_verify() {
    let (mut fixture, first_commit) = library_history("push_removal");
    fixture.remove("crates/notebook-model/src/lib.rs");
    let second_commit = fixture.commit();

    let outcome = fixture.push_needs(&[&first_commit, &second_commit]);

    assert_eq!(outcome.output, "verify\n");
}

#[test]
fn a_push_that_renames_a_markdown_file_to_another_kind_needs_verify() {
    let (fixture, first_commit) = library_history("push_rename");
    fixture.remove("README.md");
    let mut fixture = fixture.file("README.txt", "# Notebook\n");
    let second_commit = fixture.commit();

    let outcome = fixture.push_needs(&[&first_commit, &second_commit]);

    assert_eq!(outcome.output, "verify\n");
}

#[test]
fn a_branch_new_to_the_remote_needs_verify() {
    let (fixture, first_commit) = library_history("push_new_branch");

    let outcome = fixture.push_needs(&[ZERO_COMMIT, &first_commit]);

    assert_eq!(outcome.output, "verify\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_remote_commit_this_clone_lacks_needs_verify() {
    let (fixture, first_commit) = library_history("push_unknown_remote");

    let outcome = fixture.push_needs(&["1111111111111111111111111111111111111111", &first_commit]);

    assert_eq!(outcome.output, "verify\n");
    assert!(outcome.succeeded);
}

#[test]
fn push_needs_without_two_commits_fails() {
    let outcome = Fixture::new("push_needs_usage").push_needs(&["only-one"]);

    assert_eq!(
        outcome.output,
        "usage: cargo xtask push-needs <remote-commit> <local-commit>\n"
    );
    assert!(!outcome.succeeded);
}
