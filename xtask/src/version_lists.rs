use std::path::Path;

use crate::tracked_files::is_repository_top;

/// The file that holds `LIBRARY_FILE_VERSION` and the list of upgrade steps.
pub const LIBRARY_FILE_SOURCE: &str = "crates/notebook-store/src/library_file.rs";
/// The folder of the upgrade steps' SQL, one `from_version_<n>.sql` for each.
pub const UPGRADE_STEPS_FOLDER: &str = "crates/notebook-store/src/upgrades";
/// The folder of the saved library files, one `version-<n>.sqlite` for each version a step upgrades from,
/// beside files named for what else they hold; scripts open copies of them too.
pub const SAVED_FILES_FOLDER: &str = "crates/notebook-store-sqlite/tests/library-files";
/// The folder of the tests that read the saved library files.
pub const SAVED_FILES_TESTS_FOLDER: &str = "crates/notebook-store-sqlite/tests";
/// The test file that holds `SCHEMA_HASHES`, what each library file version means.
pub const SCHEMA_HASHES_SOURCE: &str = "crates/notebook-store-sqlite/tests/library_file.rs";

/// The crate whose presence in a git repository makes it Notebook's own, where the files the library checks read
/// must be there.
pub const LIBRARY_CRATE_FOLDER: &str = "crates/notebook-store";

const VERSION_DECLARATION: &str = "pub const LIBRARY_FILE_VERSION: i64 = ";
const UPGRADE_STEPS_DECLARATION: &str = "const UPGRADE_STEPS";
const SCHEMA_HASHES_DECLARATION: &str = "const SCHEMA_HASHES";
const LIST_END: &str = "];";
const STEP_FILE_START: &str = "include_str!(\"upgrades/";

/// A number written on one line of a source file, with what the line says it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberedLine {
    /// The line, counted from 1.
    pub line: usize,
    /// The number the line gives.
    pub number: i64,
    /// What the line gives beside the number: a step's file name, or a version's hash of the tables.
    pub meaning: String,
}

/// `LIBRARY_FILE_VERSION` and the line that declares it, if the text declares it.
pub fn library_file_version(text: &str) -> Option<(usize, i64)> {
    text.lines().enumerate().find_map(|(index, line)| {
        let number = line.strip_prefix(VERSION_DECLARATION)?.strip_suffix(';')?;
        Some((index + 1, number.parse().ok()?))
    })
}

/// The line that starts the list of upgrade steps, and each step: the version it upgrades from and the file it reads.
pub fn upgrade_steps(text: &str) -> Option<(usize, Vec<NumberedLine>)> {
    numbered_list(text, UPGRADE_STEPS_DECLARATION, |rest| {
        let file = rest.split_once(STEP_FILE_START)?.1.split_once('"')?.0;
        Some(file.to_owned())
    })
}

/// The line that starts `SCHEMA_HASHES`, and each of its versions with its hash of the tables.
pub fn schema_hashes(text: &str) -> Option<(usize, Vec<NumberedLine>)> {
    numbered_list(text, SCHEMA_HASHES_DECLARATION, |rest| {
        let hash = rest.trim().strip_prefix('"')?.split_once('"')?.0;
        Some(hash.to_owned())
    })
}

fn numbered_list(
    text: &str,
    declaration: &str,
    meaning_of: impl Fn(&str) -> Option<String>,
) -> Option<(usize, Vec<NumberedLine>)> {
    let mut lines = text.lines().enumerate();
    let (start, _) = lines.find(|(_, line)| line.starts_with(declaration))?;
    let mut entries = Vec::new();
    for (index, line) in lines {
        let line = line.trim();
        if line == LIST_END {
            break;
        }
        let Some((number, rest)) = line.strip_prefix('(').and_then(|line| line.split_once(','))
        else {
            continue;
        };
        if let (Ok(number), Some(meaning)) = (number.trim().parse(), meaning_of(rest)) {
            entries.push(NumberedLine {
                line: index + 1,
                number,
                meaning,
            });
        }
    }
    Some((start + 1, entries))
}

/// The number in a file name made of `prefix`, digits and `suffix`, such as `from_version_4.sql`.
pub fn number_in_name(name: &str, prefix: &str, suffix: &str) -> Option<i64> {
    let digits = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The text of a file under the root, or nothing when there is no such file.
pub fn read_optional(root: &Path, path: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(root.join(path)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {path}: {error}")),
    }
}

/// Whether the root is the top of a git repository that holds `crates/notebook-store`, so that a file the library
/// checks read is missing only when it has moved, and its absence means they cannot run.
pub fn holds_library_crate(root: &Path) -> bool {
    root.join(LIBRARY_CRATE_FOLDER).is_dir() && is_repository_top(root)
}

/// The names in a folder under the root, or none when there is no such folder.
pub fn folder_names(root: &Path, folder: &str) -> Result<Vec<String>, String> {
    let entries = match std::fs::read_dir(root.join(folder)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("cannot read the folder {folder}: {error}")),
    };
    entries
        .map(|entry| {
            entry
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .map_err(|error| format!("cannot read the folder {folder}: {error}"))
        })
        .collect()
}
