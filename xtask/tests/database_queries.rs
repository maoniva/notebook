use crate::fixture::{ALLOW_HINT, SMALL_LAYERS, small_workspace};

const NOT_CHECKED: &str = "  not checked: queries built from pieces at run time or written in a macro, and under tools/ any table of the sync engine's but sync_library, sync_records and sync_held (docs/not-yet.md)\n";

#[test]
fn a_query_outside_notebook_store_fails_naming_the_file_and_line() {
    let outcome = small_workspace("query_outside_store")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn heights() -> &'static str {\n    \"SELECT height FROM notes\"\n}\n",
        )
        .check(&["database-queries"]);

    assert_eq!(
        outcome.output,
        "database-queries | crates/notebook-view/src/lib.rs | rule 4: \
         crates/notebook-view/src/lib.rs:2 holds a database query; queries appear only in \
         notebook-store and in crates/notebook-sync/src/sync_tables.rs\n\
         database-queries: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn queries_in_notebook_store_and_words_that_only_look_like_sql_pass() {
    let outcome = small_workspace("query_inside_store")
        .member("notebook-store", &["notebook-model"])
        .layers(&SMALL_LAYERS.replace(
            "0 = [\"geometry\", \"notebook-model\"]",
            "0 = [\"geometry\", \"notebook-model\"]\n4 = [\"notebook-store\"]",
        ))
        .file(
            "crates/notebook-store/src/lib.rs",
            "pub const READ: &str = r#\"select id, text from blocks where note = ?1\"#;\n",
        )
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub const LABELS: [&str; 3] = [\"Select all\", \"update the view\", \"Begin a note\"];\n",
        )
        .check(&["database-queries"]);

    assert_eq!(
        outcome.output,
        "database-queries: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn queries_in_the_sync_engines_module_of_statements_pass_and_elsewhere_in_its_crate_fail() {
    let outcome = small_workspace("query_in_engine_statements")
        .file(
            "crates/notebook-sync/src/sync_tables.rs",
            "pub const READ: &str = \"SELECT base FROM sync_records\";\n",
        )
        .file(
            "crates/notebook-sync/src/rounds.rs",
            "pub const READ: &str = \"SELECT base FROM sync_records\";\n",
        )
        .check(&["database-queries"]);

    assert_eq!(
        outcome.output,
        "database-queries | crates/notebook-sync/src/rounds.rs | rule 4: \
         crates/notebook-sync/src/rounds.rs:1 holds a database query; queries appear only in \
         notebook-store and in crates/notebook-sync/src/sync_tables.rs\n\
         database-queries: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_raw_string_query_and_a_file_of_queries_outside_notebook_store_fail() {
    let outcome = small_workspace("query_raw_and_file")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn open() -> [&'static str; 2] {\n    [r\"PRAGMA journal_mode = WAL\", \"COMMIT\"]\n}\n",
        )
        .file("crates/notebook-app/src/tables.sql", "CREATE TABLE notes (id INTEGER);\n")
        .check(&["database-queries"]);

    assert_eq!(
        outcome.output,
        "database-queries | crates/notebook-app/src/lib.rs | rule 4: crates/notebook-app/src/lib.rs:2 \
         holds a database query; queries appear only in notebook-store and in \
         crates/notebook-sync/src/sync_tables.rs\n\
         database-queries | crates/notebook-app/src/lib.rs | rule 4: crates/notebook-app/src/lib.rs:2 \
         holds a database query; queries appear only in notebook-store and in \
         crates/notebook-sync/src/sync_tables.rs\n\
         database-queries | crates/notebook-app/src/tables.sql | rule 4: \
         crates/notebook-app/src/tables.sql:1 is a file of database queries; queries appear only in \
         notebook-store\n\
         database-queries: 3 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_tool_that_names_the_sync_engines_tables_fails_and_one_that_reads_storages_passes() {
    let outcome = small_workspace("query_engine_tables_in_tools")
        .file(
            "tools/sync-check.sh",
            "#!/bin/sh\nsqlite3 \"$library\" \"SELECT count(*) FROM blocks\"\n\
             sqlite3 \"$library\" \"SELECT count(*) FROM sync_library WHERE library_id IS NOT NULL\"\n",
        )
        .file(
            "tools/blocks.sh",
            "#!/bin/sh\nsqlite3 \"$library\" \"SELECT count(*) FROM blocks WHERE text = 'a'\"\n",
        )
        .check(&["database-queries"]);

    assert_eq!(
        outcome.output,
        "database-queries | tools/sync-check.sh | rule 4: tools/sync-check.sh:3 names sync_library, a table of \
         the sync engine's, which only notebook-sync reads and writes; a tool reads it through the \
         read-sync-library program\n\
         database-queries: 1 failure\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
