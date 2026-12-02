use std::fmt::Write as _;

use crate::fixture::{ALLOW_HINT, Fixture, small_workspace};

const NOT_CHECKED: &str = "  not checked: what each step's SQL builds and what a saved file holds, which the tests \
                           of notebook-store-sqlite check\n";

struct Library<'a> {
    version: i64,
    steps: &'a [(i64, i64)],
    step_files: &'a [i64],
    saved_files: &'a [i64],
    saved_files_read: &'a [i64],
    hashes: &'a [(i64, &'a str)],
}

const WHOLE: Library<'static> = Library {
    version: 7,
    steps: &[(4, 4), (5, 5), (6, 6)],
    step_files: &[4, 5, 6],
    saved_files: &[4, 5, 6],
    saved_files_read: &[4, 5, 6],
    hashes: &[
        (1, "a1"),
        (2, "a2"),
        (3, "a3"),
        (4, "a4"),
        (5, "a5"),
        (6, "a6"),
        (7, "a7"),
    ],
};

fn library_workspace(name: &str, library: &Library) -> Fixture {
    let mut source = format!(
        "use std::path::Path;\n\npub const LIBRARY_FILE_VERSION: i64 = {};\n\nconst UPGRADE_STEPS: [(i64, &str); {}] = [\n",
        library.version,
        library.steps.len()
    );
    for (from_version, file_version) in library.steps {
        writeln!(
            source,
            "    ({from_version}, include_str!(\"upgrades/from_version_{file_version}.sql\")),"
        )
        .unwrap();
    }
    source.push_str("];\n");
    let mut hashes = format!(
        "use rusqlite::Connection;\n\nconst SCHEMA_HASHES: [(i64, &str); {}] = [\n",
        library.hashes.len()
    );
    for (version, hash) in library.hashes {
        writeln!(hashes, "    ({version}, \"{hash}\"),").unwrap();
    }
    hashes.push_str("];\n");
    let mut upgrading = String::new();
    for version in library.saved_files_read {
        writeln!(
            upgrading,
            "const VERSION_{version}: &[u8] = include_bytes!(\"library-files/version-{version}.sqlite\");"
        )
        .unwrap();
    }
    let mut fixture = small_workspace(name)
        .file("crates/notebook-store/src/library_file.rs", &source)
        .file("crates/notebook-store/src/upgrades/notes.txt", "not a step")
        .file(
            "crates/notebook-store-sqlite/tests/library_file.rs",
            &hashes,
        )
        .file(
            "crates/notebook-store-sqlite/tests/upgrading.rs",
            &upgrading,
        );
    for version in library.step_files {
        fixture = fixture.file(
            &format!("crates/notebook-store/src/upgrades/from_version_{version}.sql"),
            "the step from this version\n",
        );
    }
    for version in library.saved_files {
        fixture = fixture.file(
            &format!("crates/notebook-store-sqlite/tests/library-files/version-{version}.sqlite"),
            "SQLite format 3",
        );
    }
    fixture
}

#[test]
fn steps_saved_files_and_hashes_for_every_version_pass() {
    let outcome = library_workspace("library_versions_whole", &WHOLE).check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_workspace_without_the_library_file_passes() {
    let outcome = small_workspace("library_versions_absent").check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_gap_a_wrong_file_and_a_step_too_far_in_the_upgrade_steps_fail() {
    let library = Library {
        steps: &[(4, 4), (6, 5), (7, 7)],
        step_files: &[4, 5, 6, 7],
        ..WHOLE
    };
    let outcome =
        library_workspace("library_versions_steps", &library).check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions | crates/notebook-store/src/library_file.rs | rule 20: \
         crates/notebook-store/src/library_file.rs:7 the upgrade step from version 6 reads from_version_5.sql; \
         each step reads the file of the version it upgrades from\n\
         library-versions | crates/notebook-store/src/library_file.rs | rule 20: \
         crates/notebook-store/src/library_file.rs:8 an upgrade step from version 7, which is not below \
         LIBRARY_FILE_VERSION 7; raise LIBRARY_FILE_VERSION with the step\n\
         library-versions | crates/notebook-store/src/library_file.rs | rule 20: \
         crates/notebook-store/src/library_file.rs:3 LIBRARY_FILE_VERSION is 7 and no upgrade step is from \
         version 5; the steps run from version 4 to 6 with no gap\n\
         library-versions | crates/notebook-store/src/upgrades/from_version_6.sql | rule 20: \
         crates/notebook-store/src/upgrades/from_version_6.sql is not in UPGRADE_STEPS\n\
         library-versions: 4 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_version_two_branches_both_took_fails_in_the_steps_and_the_hashes() {
    let library = Library {
        steps: &[(4, 4), (5, 5), (6, 6), (6, 6)],
        hashes: &[
            (1, "a1"),
            (2, "a2"),
            (3, "a3"),
            (4, "a4"),
            (5, "a5"),
            (6, "a6"),
            (7, "a7"),
            (7, "b7"),
        ],
        ..WHOLE
    };
    let outcome =
        library_workspace("library_versions_doubled", &library).check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions | crates/notebook-store/src/library_file.rs | rule 20: \
         crates/notebook-store/src/library_file.rs:9 a second upgrade step from version 6; the branch that \
         merges second takes the next version\n\
         library-versions | crates/notebook-store-sqlite/tests/library_file.rs | rule 20: \
         crates/notebook-store-sqlite/tests/library_file.rs:11 SCHEMA_HASHES has a second line for version 7, b7 \
         beside a7; the branch that merges second takes the next version\n\
         library-versions: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_saved_file_missing_unread_or_of_no_step_fails() {
    let library = Library {
        saved_files: &[3, 4, 6],
        saved_files_read: &[3, 4],
        ..WHOLE
    };
    let outcome =
        library_workspace("library_versions_saved", &library).check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions | crates/notebook-store-sqlite/tests/library-files | rule 20: \
         crates/notebook-store-sqlite/tests/library-files has no version-5.sqlite, a saved file of the version \
         the upgrade step from 5 upgrades\n\
         library-versions | crates/notebook-store-sqlite/tests/library-files/version-3.sqlite | rule 20: \
         crates/notebook-store-sqlite/tests/library-files/version-3.sqlite is a saved file of version 3, from \
         which no upgrade step runs\n\
         library-versions | crates/notebook-store-sqlite/tests/library-files/version-6.sqlite | rule 20: \
         crates/notebook-store-sqlite/tests/library-files/version-6.sqlite is read by no test of \
         notebook-store-sqlite; read it with include_bytes! in the test of the upgrades\n\
         library-versions: 3 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn schema_hashes_with_a_version_missing_or_above_the_library_file_version_fail() {
    let library = Library {
        hashes: &[
            (1, "a1"),
            (2, "a2"),
            (4, "a4"),
            (5, "a5"),
            (6, "a6"),
            (7, "a7"),
            (8, "a8"),
        ],
        ..WHOLE
    };
    let outcome =
        library_workspace("library_versions_hashes", &library).check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        "library-versions | crates/notebook-store-sqlite/tests/library_file.rs | rule 20: \
         crates/notebook-store-sqlite/tests/library_file.rs:10 SCHEMA_HASHES has a line for version 8, above \
         LIBRARY_FILE_VERSION 7\n\
         library-versions | crates/notebook-store-sqlite/tests/library_file.rs | rule 20: \
         crates/notebook-store-sqlite/tests/library_file.rs:3 SCHEMA_HASHES has no line for version 3; it has \
         one line for each version from 1 to 7\n\
         library-versions: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_repository_with_notebook_store_but_without_its_library_file_cannot_run() {
    let outcome = small_workspace("library_versions_moved")
        .member("notebook-store", &[])
        .tracked_by_git(&["crates/notebook-store/Cargo.toml"])
        .check(&["library-versions"]);

    assert_eq!(
        outcome.output,
        format!(
            "library-versions: could not run: crates/notebook-store/src/library_file.rs is missing from a git \
             repository that holds crates/notebook-store; it declares LIBRARY_FILE_VERSION and UPGRADE_STEPS\n{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}
