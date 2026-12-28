use notebook_model::IgnoredWords;

use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::rows::text;

/// Every ignored word.
pub fn read_ignored_words(database: &mut impl Database) -> Result<IgnoredWords, StoreError> {
    database
        .run("SELECT word FROM ignored_words", &[])?
        .iter()
        .map(|row| Ok(text(row, 0)?.to_owned()))
        .collect()
}

/// Writes the words of `ignored` that the file does not hold, and removes none.
pub fn write_ignored_words(
    database: &mut impl Database,
    ignored: &IgnoredWords,
) -> Result<(), StoreError> {
    for word in ignored.iter() {
        database.run(
            "INSERT INTO ignored_words (word) VALUES (:word) ON CONFLICT DO NOTHING",
            &[(":word", Value::Text(word.to_owned()))],
        )?;
    }
    Ok(())
}
