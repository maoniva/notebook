use notebook_model::{BlockId, Id, NoteId, NotebookId};
use notebook_store::{ContentId, StoreError, Value};

pub(super) fn kind_and_id(content: ContentId) -> (i64, Value) {
    let kind = match content {
        ContentId::Notebook(_) => 0,
        ContentId::Note(_) => 1,
        ContentId::Block(_) => 2,
        ContentId::LibrarySettings => 3,
        ContentId::IgnoredWords => 4,
    };
    (kind, Value::Bytes(content.id().to_bytes().to_vec()))
}

pub(super) fn content_of_row(kind: &Value, id: &Value) -> Result<ContentId, StoreError> {
    let Value::Bytes(id) = id else {
        return Err(bad_row("a record's id is not bytes"));
    };
    let id = Id::from_bytes(
        id.as_slice()
            .try_into()
            .map_err(|_wrong_length| bad_row("a record's id is not 16 bytes"))?,
    );
    match kind {
        Value::Integer(0) => Ok(ContentId::Notebook(NotebookId::new(id))),
        Value::Integer(1) => Ok(ContentId::Note(NoteId::new(id))),
        Value::Integer(2) => Ok(ContentId::Block(BlockId::new(id))),
        Value::Integer(3) => Ok(ContentId::LibrarySettings),
        Value::Integer(4) => Ok(ContentId::IgnoredWords),
        _ => Err(bad_row("a record's kind is not 0 to 4")),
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
