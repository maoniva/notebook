use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use notebook_store::{Database, DatabaseError, Row, Value};
use rusqlite::types::{ToSql, Value as SqliteValue};
use rusqlite::{Connection, hooks::Action};

/// How many statements have written a row of the blocks table, shared with the connection that counts them.
#[derive(Clone, Default)]
pub struct BlockWrites {
    statements: Arc<AtomicUsize>,
    wrote_blocks: Arc<AtomicBool>,
}

impl BlockWrites {
    pub fn count(&self) -> usize {
        self.statements.load(Ordering::SeqCst)
    }
}

pub struct BlockWritingStatements {
    connection: Connection,
    writes: BlockWrites,
}

impl BlockWritingStatements {
    pub fn open(path: &Path, writes: BlockWrites) -> Result<Self, DatabaseError> {
        let mut connection = Connection::open(path).map_err(|error| database_error(&error))?;
        let wrote_blocks = Arc::clone(&writes.wrote_blocks);
        connection
            .update_hook(Some(move |_: Action, _: &str, table: &str, _: i64| {
                if table == "blocks" {
                    wrote_blocks.store(true, Ordering::SeqCst);
                }
            }))
            .map_err(|error| database_error(&error))?;
        Ok(Self { connection, writes })
    }
}

fn database_error(error: &rusqlite::Error) -> DatabaseError {
    match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::ConstraintViolation) => {
            DatabaseError::table_rule_broken(error.to_string())
        }
        _ => DatabaseError::new(error.to_string()),
    }
}

fn to_sqlite(value: &Value) -> SqliteValue {
    match value {
        Value::Null => SqliteValue::Null,
        Value::Integer(number) => SqliteValue::Integer(*number),
        Value::Text(text) => SqliteValue::Text(text.clone()),
        Value::Bytes(bytes) => SqliteValue::Blob(bytes.clone()),
    }
}

fn from_sqlite(value: SqliteValue) -> Result<Value, DatabaseError> {
    match value {
        SqliteValue::Null => Ok(Value::Null),
        SqliteValue::Integer(number) => Ok(Value::Integer(number)),
        SqliteValue::Text(text) => Ok(Value::Text(text)),
        SqliteValue::Blob(bytes) => Ok(Value::Bytes(bytes)),
        SqliteValue::Real(_) => Err(DatabaseError::new("a column holds a real number")),
    }
}

impl BlockWritingStatements {
    fn query(&self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare_cached(sql)
            .map_err(|error| database_error(&error))?;
        let column_count = statement.column_count();
        let sqlite_values: Vec<SqliteValue> =
            values.iter().map(|(_, value)| to_sqlite(value)).collect();
        let named: Vec<(&str, &dyn ToSql)> = values
            .iter()
            .zip(&sqlite_values)
            .map(|((name, _), value)| (*name, value as &dyn ToSql))
            .collect();
        let mut rows = statement
            .query(named.as_slice())
            .map_err(|error| database_error(&error))?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|error| database_error(&error))? {
            let values = (0..column_count)
                .map(|column| {
                    row.get::<_, SqliteValue>(column)
                        .map_err(|error| database_error(&error))
                        .and_then(from_sqlite)
                })
                .collect::<Result<Row, _>>()?;
            result.push(values);
        }
        Ok(result)
    }
}

impl Database for BlockWritingStatements {
    fn run_batch(&mut self, sql: &str) -> Result<(), DatabaseError> {
        self.connection
            .execute_batch(sql)
            .map_err(|error| database_error(&error))
    }

    fn run(&mut self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError> {
        self.writes.wrote_blocks.store(false, Ordering::SeqCst);
        let rows = self.query(sql, values);
        if self.writes.wrote_blocks.swap(false, Ordering::SeqCst) {
            self.writes.statements.fetch_add(1, Ordering::SeqCst);
        }
        rows
    }

    fn read_pragma(&mut self, name: &str) -> Result<Value, DatabaseError> {
        let value: SqliteValue = self
            .connection
            .pragma_query_value(None, name, |row| row.get(0))
            .map_err(|error| database_error(&error))?;
        from_sqlite(value)
    }

    fn set_pragma(&mut self, name: &str, value: Value) -> Result<(), DatabaseError> {
        self.connection
            .pragma(None, name, to_sqlite(&value), |_| Ok(()))
            .map_err(|error| database_error(&error))
    }

    fn copy_file(&mut self, _copy: &Path) -> Result<(), DatabaseError> {
        Err(DatabaseError::new("the tests' connection keeps no copies"))
    }

    fn write_ahead_log_bytes(&self) -> Result<u64, DatabaseError> {
        Ok(0)
    }
}
