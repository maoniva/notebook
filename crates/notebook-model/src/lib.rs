//! The values that make up what a person writes: ids, order keys, blocks, spans, text offsets, text positions,
//! selections and fragments.
//!
//! Every value here is pure: nothing reads the clock, makes random numbers or does input or output. Ids and times
//! are made from values passed in from outside, so a test with a fixed clock and fixed random bytes gets fixed
//! values.

mod block;
mod fragment;
mod id;
mod list_numbering;
mod order_key;
mod selection;
mod text;

pub use block::{Block, BlockError, BlockParts, Kind, NoteBlock};
pub use fragment::{Fragment, FragmentBlock, FragmentError};
pub use id::{BlockId, Id, NoteId, NotebookId, Time};
pub use list_numbering::{ListNumbering, ListNumberingAbove};
pub use order_key::{OrderKey, OrderKeyError};
pub use selection::{Affinity, Selection, TextPosition};
pub use text::{Formats, Indent, IndentError, Span, TextOffset, TextOffsetError};
