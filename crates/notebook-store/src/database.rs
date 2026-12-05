use std::error::Error;
use std::fmt;
use std::path::Path;

/// One of the four values the tables hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// No value.
    Null,
    /// A 64-bit integer.
    Integer(i64),
    /// UTF-8 text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
}

/// How the storage thread opens a library file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccess {
    /// To read and write it, making it when it does not exist.
    ReadAndWrite,
    /// Only to read it: the database refuses every write, and a file that does not exist is not made.
    ReadOnly,
}

/// One row a statement returned, its values in the order of the statement's columns.
pub type Row = Vec<Value>;

/// A failure reported by the database, with its own message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseError {
    message: String,
    breaks_a_table_rule: bool,
}

impl DatabaseError {
    /// A failure with the database's own message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            breaks_a_table_rule: false,
        }
    }

    /// A statement refused because what it writes breaks a rule of the tables, such as a unique index, a column that
    /// holds no null or a row another refers to, with the database's own message.
    #[must_use]
    pub fn table_rule_broken(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            breaks_a_table_rule: true,
        }
    }

    /// Whether the statement was refused for breaking a rule of the tables, and not for a failure of the database
    /// itself, such as a full disk.
    #[must_use]
    pub const fn breaks_a_table_rule(&self) -> bool {
        self.breaks_a_table_rule
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for DatabaseError {}

/// The small interface through which `notebook-store` talks to a database connection.
///
/// Every statement comes from `notebook-store`; an implementation only runs what it is given.
pub trait Database {
    /// Runs statements that return no rows, such as the ones that create the tables or begin a transaction.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    fn run_batch(&mut self, sql: &str) -> Result<(), DatabaseError>;

    /// Runs one statement with values bound by name, such as `:id`, and returns every row it gives.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    fn run(&mut self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError>;

    /// Reads the pragma `name`.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, such as when the file is not a database.
    fn read_pragma(&mut self, name: &str) -> Result<Value, DatabaseError>;

    /// Sets the pragma `name` to `value`.
    ///
    /// # Errors
    ///
    /// Returns the database's failure.
    fn set_pragma(&mut self, name: &str, value: Value) -> Result<(), DatabaseError>;

    /// Writes a copy of the database file at `copy`, byte for byte. `notebook-store` first moves the log into the
    /// file, so the copy holds everything committed.
    ///
    /// # Errors
    ///
    /// Returns the database's failure, or the operating system's when the copy cannot be written.
    fn copy_file(&mut self, copy: &Path) -> Result<(), DatabaseError>;

    /// The size in bytes of the file's write-ahead log, or 0 when it has none.
    ///
    /// # Errors
    ///
    /// Returns the operating system's failure to read the log's size.
    fn write_ahead_log_bytes(&self) -> Result<u64, DatabaseError>;
}

impl<D: Database + ?Sized> Database for &mut D {
    fn run_batch(&mut self, sql: &str) -> Result<(), DatabaseError> {
        (**self).run_batch(sql)
    }

    fn run(&mut self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError> {
        (**self).run(sql, values)
    }

    fn read_pragma(&mut self, name: &str) -> Result<Value, DatabaseError> {
        (**self).read_pragma(name)
    }

    fn set_pragma(&mut self, name: &str, value: Value) -> Result<(), DatabaseError> {
        (**self).set_pragma(name, value)
    }

    fn copy_file(&mut self, copy: &Path) -> Result<(), DatabaseError> {
        (**self).copy_file(copy)
    }

    fn write_ahead_log_bytes(&self) -> Result<u64, DatabaseError> {
        (**self).write_ahead_log_bytes()
    }
}
