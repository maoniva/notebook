use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteId, OrderKey, Span, TextOffset, Time,
};

use crate::database::{Row, Value};
use crate::error::StoreError;
use crate::generated_text_bytes::{
    annotations_from_bytes, annotations_to_bytes, sources_from_bytes, sources_to_bytes,
};

const SPAN_RECORD_BYTES: usize = 9;

/// The columns of a block row, in the order every block query selects them.
pub const BLOCK_COLUMNS: &str =
    "id, order_key, kind, checkbox_checked, indent, text, spans, sources, annotations";

pub fn bad_row(reason: impl Into<String>) -> StoreError {
    StoreError::BadRow(reason.into())
}

pub fn integer(row: &Row, column: usize) -> Result<i64, StoreError> {
    match row.get(column) {
        Some(Value::Integer(value)) => Ok(*value),
        other => Err(bad_row(format!(
            "column {column} holds {other:?}, not an integer"
        ))),
    }
}

pub fn optional_integer(row: &Row, column: usize) -> Result<Option<i64>, StoreError> {
    match row.get(column) {
        Some(Value::Null) => Ok(None),
        _ => integer(row, column).map(Some),
    }
}

pub fn bytes(row: &Row, column: usize) -> Result<&[u8], StoreError> {
    match row.get(column) {
        Some(Value::Bytes(value)) => Ok(value),
        other => Err(bad_row(format!(
            "column {column} holds {other:?}, not bytes"
        ))),
    }
}

pub fn text(row: &Row, column: usize) -> Result<&str, StoreError> {
    match row.get(column) {
        Some(Value::Text(value)) => Ok(value),
        other => Err(bad_row(format!(
            "column {column} holds {other:?}, not text"
        ))),
    }
}

pub fn optional_text(row: &Row, column: usize) -> Result<Option<String>, StoreError> {
    match row.get(column) {
        Some(Value::Null) => Ok(None),
        _ => text(row, column).map(|text| Some(text.to_owned())),
    }
}

pub fn id(row: &Row, column: usize) -> Result<Id, StoreError> {
    let bytes = bytes(row, column)?;
    let bytes = bytes
        .try_into()
        .map_err(|error| bad_row(format!("an id is {} bytes, not 16: {error}", bytes.len())))?;
    Ok(Id::from_bytes(bytes))
}

pub fn optional_id(row: &Row, column: usize) -> Result<Option<Id>, StoreError> {
    match row.get(column) {
        Some(Value::Null) => Ok(None),
        _ => id(row, column).map(Some),
    }
}

pub fn time(row: &Row, column: usize) -> Result<Time, StoreError> {
    integer(row, column).map(Time::from_unix_millis)
}

pub fn whole_number<T: TryFrom<i64>>(row: &Row, column: usize) -> Result<T, StoreError> {
    let value = integer(row, column)?;
    T::try_from(value)
        .map_err(|_out_of_range| bad_row(format!("column {column} holds {value}, out of range")))
}

pub fn id_value(id: Id) -> Value {
    Value::Bytes(id.to_bytes().to_vec())
}

pub const fn time_value(time: Time) -> Value {
    Value::Integer(time.unix_millis())
}

pub fn number_value(number: impl Into<i64>) -> Value {
    Value::Integer(number.into())
}

/// The block in a row of [`BLOCK_COLUMNS`] starting at `first`.
pub fn block_from_row(row: &Row, first: usize) -> Result<Block, StoreError> {
    let text = text(row, first + 5)?.to_owned();
    let spans = spans_from_bytes(&text, bytes(row, first + 6)?)?;
    let sources = sources_from_bytes(&text, bytes(row, first + 7)?)?;
    let annotations = annotations_from_bytes(&text, bytes(row, first + 8)?)?;
    let order_key = OrderKey::from_bytes(bytes(row, first + 1)?.to_vec())
        .map_err(|error| bad_row(error.to_string()))?;
    let indent =
        Indent::new(whole_number(row, first + 4)?).map_err(|error| bad_row(error.to_string()))?;
    let parts = BlockParts {
        id: BlockId::new(id(row, first)?),
        order_key,
        kind: kind_from_numbers(integer(row, first + 2)?, integer(row, first + 3)?)?,
        indent,
        text,
        spans,
        sources,
        annotations,
    };
    Block::new(parts.with_older_line_breaks_as_spaces()).map_err(|error| bad_row(error.to_string()))
}

/// The values a block's row is written with, bound by the names of [`BLOCK_COLUMNS`], and `:note_id`.
pub fn block_values(note: NoteId, block: &Block) -> Vec<(&'static str, Value)> {
    let (kind, checkbox_checked) = block.kind().stored_numbers();
    vec![
        (":id", id_value(block.id().id())),
        (":note_id", id_value(note.id())),
        (
            ":order_key",
            Value::Bytes(block.order_key().as_bytes().to_vec()),
        ),
        (":kind", number_value(kind)),
        (":checkbox_checked", number_value(checkbox_checked)),
        (":indent", number_value(block.indent().get())),
        (":text", Value::Text(block.text().to_owned())),
        (":spans", Value::Bytes(spans_to_bytes(block.spans()))),
        (":sources", Value::Bytes(sources_to_bytes(block.sources()))),
        (
            ":annotations",
            Value::Bytes(annotations_to_bytes(block.annotations())),
        ),
    ]
}

pub fn kind_from_numbers(kind: i64, checkbox_checked: i64) -> Result<Kind, StoreError> {
    u8::try_from(kind)
        .ok()
        .zip(u8::try_from(checkbox_checked).ok())
        .and_then(|(kind, checked)| Kind::from_stored_numbers(kind, checked))
        .ok_or_else(|| {
            bad_row(format!(
                "kind {kind} with checkbox_checked {checkbox_checked}"
            ))
        })
}

fn spans_to_bytes(spans: &[Span]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(spans.len() * SPAN_RECORD_BYTES);
    for span in spans {
        bytes.extend_from_slice(&offset_bytes(span.start));
        bytes.extend_from_slice(&offset_bytes(span.end));
        bytes.push(span.formats.bits());
    }
    bytes
}

/// A text offset as storage keeps it: four bytes, least significant first.
pub fn offset_bytes(offset: TextOffset) -> [u8; 4] {
    u32::try_from(offset.get())
        .expect("a block's text is shorter than 4 GB")
        .to_le_bytes()
}

fn spans_from_bytes(text: &str, bytes: &[u8]) -> Result<Vec<Span>, StoreError> {
    let (records, rest) = bytes.as_chunks::<SPAN_RECORD_BYTES>();
    if !rest.is_empty() {
        return Err(bad_row("the spans are not whole 9-byte records"));
    }
    records
        .iter()
        .map(|record| {
            let offset = |at: usize| {
                let number = u32::from_le_bytes([
                    record[at],
                    record[at + 1],
                    record[at + 2],
                    record[at + 3],
                ]);
                let byte = usize::try_from(number)
                    .map_err(|error| bad_row(format!("a span offset is too large: {error}")))?;
                TextOffset::new(text, byte).map_err(|error| bad_row(error.to_string()))
            };
            Ok(Span {
                start: offset(0)?,
                end: offset(4)?,
                formats: Formats::from_bits(record[8])
                    .ok_or_else(|| bad_row("a span names an unknown format"))?,
            })
        })
        .collect()
}
