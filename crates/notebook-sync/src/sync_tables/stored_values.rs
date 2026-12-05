use notebook_store::{ContentId, StoreError, Value};

pub(super) fn kind_and_id(content: ContentId) -> (i64, Value) {
    match content {
        ContentId::Notebook(notebook) => (0, Value::Bytes(notebook.id().to_bytes().to_vec())),
        ContentId::Note(note) => (1, Value::Bytes(note.id().to_bytes().to_vec())),
        ContentId::Block(block) => (2, Value::Bytes(block.id().to_bytes().to_vec())),
    }
}

pub(super) fn integer(value: &Value, table: &str) -> Result<i64, StoreError> {
    match value {
        Value::Integer(number) => Ok(*number),
        _ => Err(bad_row(format!("a number of {table} is not an integer"))),
    }
}

pub(super) fn number<T>(stored: i64, new: impl Fn(u64) -> Option<T>) -> Result<T, StoreError> {
    u64::try_from(stored)
        .ok()
        .and_then(new)
        .ok_or_else(|| bad_row(format!("the number {stored} is out of its range")))
}

pub(super) fn stored_number(number: u64) -> Value {
    Value::Integer(i64::try_from(number).unwrap_or(i64::MAX))
}

pub(super) fn bad_row(reason: impl Into<String>) -> StoreError {
    StoreError::BadRow(reason.into())
}
