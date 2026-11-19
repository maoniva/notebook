//! The values that make up what a person writes: ids, order keys, blocks, spans, text offsets and selections.
//!
//! Every value here is pure: nothing reads the clock, makes random numbers or does input or output. Ids and times
//! are made from values passed in from outside, so a test with a fixed clock and fixed random bytes gets fixed
//! values.

mod block;
mod id;
mod order_key;
mod text;

pub use block::{Block, BlockError, BlockParts, Kind};
pub use id::{BlockId, Id, NoteId, NotebookId, Time};
pub use order_key::{OrderKey, OrderKeyError};
pub use text::{Formats, Indent, IndentError, Span, TextOffset, TextOffsetError};
