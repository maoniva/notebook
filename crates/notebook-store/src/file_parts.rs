use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::library_file::in_write_transaction;
use crate::rows::integer;

/// Tables in the library file that another crate owns, with a version number of their own.
///
/// Its version is the number of its steps: step `n`, counted from 0, turns the part's tables of version `n` into
/// those of version `n + 1`, and version 0 is a file without the part. A step is never edited once a file may hold
/// what it made. Its tables start with its name, and its statements name no other table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilePart {
    /// The part's name, which its tables start with.
    pub name: &'static str,
    /// One SQL text for each version.
    pub steps: &'static [&'static str],
}

impl FilePart {
    /// The version the program knows: the number of its steps.
    #[must_use]
    pub fn version(&self) -> i64 {
        i64::try_from(self.steps.len()).unwrap_or(i64::MAX)
    }
}

/// Refuses the file when it holds any of `file_parts` at a newer version than the program's, then runs each part's
/// missing steps, each step in one transaction with the part's new number.
pub fn open_file_parts(
    database: &mut impl Database,
    file_parts: &[FilePart],
) -> Result<(), StoreError> {
    let mut file_versions = Vec::with_capacity(file_parts.len());
    for part in file_parts {
        let file_version = read_part_version(database, part.name)?;
        if file_version > part.version() {
            return Err(StoreError::NewerFilePart {
                name: part.name.to_owned(),
                part_version: file_version,
                known_version: part.version(),
            });
        }
        file_versions.push(file_version);
    }
    for (part, file_version) in file_parts.iter().zip(file_versions) {
        let first_step = usize::try_from(file_version).unwrap_or(0);
        for (from_version, step) in (file_version..).zip(&part.steps[first_step..]) {
            in_write_transaction(database, |database| {
                database.run_batch(step)?;
                database.run(
                    "INSERT INTO file_parts (name, version) VALUES (:name, :version) \
                     ON CONFLICT (name) DO UPDATE SET version = excluded.version",
                    &[
                        (":name", Value::Text(part.name.to_owned())),
                        (":version", Value::Integer(from_version + 1)),
                    ],
                )?;
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// Checks, changing nothing, that each of `file_parts` is at its version in the file behind `database`, for a file
/// opened only to read.
pub fn check_file_parts_to_read(
    database: &mut impl Database,
    file_parts: &[FilePart],
) -> Result<(), StoreError> {
    for part in file_parts {
        let part_version = read_part_version(database, part.name)?;
        let known_version = part.version();
        let name = part.name.to_owned();
        if part_version > known_version {
            return Err(StoreError::NewerFilePart {
                name,
                part_version,
                known_version,
            });
        }
        if part_version < known_version {
            return Err(StoreError::OlderFilePartToRead {
                name,
                part_version,
                known_version,
            });
        }
    }
    Ok(())
}

fn read_part_version(database: &mut impl Database, name: &str) -> Result<i64, StoreError> {
    let rows = database.run(
        "SELECT version FROM file_parts WHERE name = :name",
        &[(":name", Value::Text(name.to_owned()))],
    )?;
    rows.first().map_or(Ok(0), |row| integer(row, 0))
}
