use crate::checks::{Check, Violation, line_violation};
use crate::source_files::has_extension;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "database-queries",
    rule: 4,
    summary: "database queries appear only in notebook-store and in the sync engine's module of statements",
    limits: Some(
        "queries built from pieces at run time or written in a macro, and under tools/ any table of the sync \
         engine's but sync_library, sync_records and sync_held (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const QUERY_CRATE: &str = "notebook-store";
const ENGINE_STATEMENTS: &str = "crates/notebook-sync/src/sync_tables.rs";
const QUERY_FILE_EXTENSION: &str = "sql";
const TOOLS_FOLDER: &str = "tools/";
const ENGINE_TABLES: &[&str] = &["sync_library", "sync_records", "sync_held"];
const ENGINE_TABLES_READER: &str = "read-sync-library";
const TRANSACTION_WORDS: &[&str] = &[
    "begin",
    "commit",
    "rollback",
    "savepoint",
    "release",
    "vacuum",
    "analyze",
    "reindex",
    "attach",
    "detach",
];
const SCHEMA_OBJECTS: &[&str] = &[
    "table",
    "index",
    "unique",
    "view",
    "trigger",
    "virtual",
    "temp",
    "temporary",
    "if",
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let files = workspace.source_files()?;
    let mut violations = Vec::new();
    let problem = format!(
        "holds a database query; queries appear only in {QUERY_CRATE} and in {ENGINE_STATEMENTS}"
    );
    for file in files
        .rust
        .iter()
        .filter(|file| !file.is_in_crate(QUERY_CRATE) && file.path != ENGINE_STATEMENTS)
    {
        for token in &file.tokens {
            if file.string_contents(token).is_some_and(is_query) {
                violations.push(line_violation(4, &file.path, token.line, &problem));
            }
        }
    }
    for file in files.other.iter().filter(|file| {
        has_extension(&file.path, QUERY_FILE_EXTENSION) && !file.is_in_crate(QUERY_CRATE)
    }) {
        let problem =
            format!("is a file of database queries; queries appear only in {QUERY_CRATE}");
        violations.push(line_violation(4, &file.path, 1, &problem));
    }
    for file in files
        .rust
        .iter()
        .chain(&files.other)
        .filter(|file| file.path.starts_with(TOOLS_FOLDER))
    {
        violations.extend(engine_tables_named(&file.path, &file.text));
    }
    Ok(violations)
}

fn engine_tables_named(path: &str, text: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let words = line.split(|character: char| !character.is_alphanumeric() && character != '_');
        for table in words.filter(|word| ENGINE_TABLES.contains(word)) {
            let problem = format!(
                "names {table}, a table of the sync engine's, which only notebook-sync reads and writes; a tool \
                 reads it through the {ENGINE_TABLES_READER} program"
            );
            violations.push(line_violation(4, path, index + 1, &problem));
        }
    }
    violations
}

fn is_query(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    let second = rest.first().map_or("", String::as_str);
    let has = |word: &str| rest.iter().any(|other| other == word);
    match first.as_str() {
        "select" => has("from"),
        "insert" => matches!(second, "into" | "or"),
        "replace" => second == "into",
        "update" => has("set"),
        "delete" => second == "from",
        "create" | "drop" => SCHEMA_OBJECTS.contains(&second),
        "alter" => second == "table",
        "pragma" => !second.is_empty(),
        "with" => has("select"),
        word => TRANSACTION_WORDS.contains(&word) && starts_with_capitals(text, word),
    }
}

fn starts_with_capitals(text: &str, word: &str) -> bool {
    text.trim_start().starts_with(word.to_uppercase().as_str())
}
